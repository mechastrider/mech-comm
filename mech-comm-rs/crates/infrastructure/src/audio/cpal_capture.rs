use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use crossbeam_channel::{bounded, Receiver, Sender};
use mech_comm_application::ports::AudioCapture;
use mech_comm_domain::{AppError, AppResult, AudioCaptureMetrics, AudioChunk, AudioDevice};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;

const TARGET_SAMPLE_RATE: u32 = 16000;
const TARGET_CHANNELS: u16 = 1;
const CHANNEL_CAPACITY: usize = 200;

struct SharedState {
    stream: parking_lot::Mutex<Option<cpal::Stream>>,
    listening: AtomicBool,
    captured: AtomicU64,
    dropped: AtomicU64,
    last_rms: parking_lot::Mutex<f32>,
}

pub struct CpalAudioCapture {
    state: Arc<SharedState>,
    selected_device_name: Option<String>,
    rx: parking_lot::Mutex<Option<Receiver<AudioChunk>>>,
}

impl Default for CpalAudioCapture {
    fn default() -> Self {
        Self::new()
    }
}

impl CpalAudioCapture {
    pub fn new() -> Self {
        Self {
            state: Arc::new(SharedState {
                stream: parking_lot::Mutex::new(None),
                listening: AtomicBool::new(false),
                captured: AtomicU64::new(0),
                dropped: AtomicU64::new(0),
                last_rms: parking_lot::Mutex::new(0.0),
            }),
            selected_device_name: None,
            rx: parking_lot::Mutex::new(None),
        }
    }

    pub fn receiver(&self) -> Option<Receiver<AudioChunk>> {
        self.rx.lock().clone()
    }

    fn build_stream_config(device: &cpal::Device) -> AppResult<cpal::StreamConfig> {
        let supported = device
            .supported_input_configs()
            .map_err(|e| AppError::Audio {
                msg: format!("failed to query supported configs: {e}"),
            })?
            .find(|c| {
                c.channels() == TARGET_CHANNELS
                    && c.min_sample_rate() <= TARGET_SAMPLE_RATE
                    && c.max_sample_rate() >= TARGET_SAMPLE_RATE
                    && c.sample_format() == cpal::SampleFormat::F32
            })
            .ok_or_else(|| AppError::Audio {
                msg: format!(
                    "device does not support {}ch f32 @ {TARGET_SAMPLE_RATE}Hz",
                    TARGET_CHANNELS
                ),
            })?;

        Ok(supported.with_sample_rate(TARGET_SAMPLE_RATE).config())
    }

    fn open_stream(state: &Arc<SharedState>, tx: Sender<AudioChunk>) -> AppResult<cpal::Stream> {
        let host = cpal::default_host();
        let device = host.default_input_device().ok_or_else(|| AppError::Audio {
            msg: "no default input device available".into(),
        })?;
        let config = Self::build_stream_config(&device)?;
        let sample_rate = config.sample_rate;
        let channels = config.channels;
        let start_instant = Instant::now();
        let state = state.clone();

        let stream = device
            .build_input_stream(
                &config,
                move |data: &[f32], _: &cpal::InputCallbackInfo| {
                    if !state.listening.load(Ordering::Relaxed) {
                        return;
                    }
                    let samples: Vec<i16> = data.iter().map(|&s| f32_to_i16(s)).collect();
                    let timestamp_ms = start_instant.elapsed().as_millis() as u64;
                    let chunk = AudioChunk {
                        samples,
                        sample_rate,
                        channels,
                        timestamp_ms,
                    };

                    let rms = compute_rms(data);
                    *state.last_rms.lock() = rms;

                    if tx.try_send(chunk).is_err() {
                        state.dropped.fetch_add(1, Ordering::Relaxed);
                    } else {
                        state.captured.fetch_add(1, Ordering::Relaxed);
                    }
                },
                |err| {
                    tracing::error!("audio stream error: {err}");
                },
                None,
            )
            .map_err(|e| AppError::Audio {
                msg: format!("failed to build stream: {e}"),
            })?;

        Ok(stream)
    }

    fn open_stream_for_device(
        state: &Arc<SharedState>,
        tx: Sender<AudioChunk>,
        device_name: &str,
    ) -> AppResult<cpal::Stream> {
        let host = cpal::default_host();
        let device = host
            .input_devices()
            .map_err(|e| AppError::Audio {
                msg: format!("failed to enumerate devices: {e}"),
            })?
            .find(|d| {
                d.description()
                    .map(|n| n.to_string() == device_name)
                    .unwrap_or(false)
            })
            .ok_or_else(|| AppError::Audio {
                msg: format!("device not found: {device_name}"),
            })?;
        let config = Self::build_stream_config(&device)?;
        let sample_rate = config.sample_rate;
        let channels = config.channels;
        let start_instant = Instant::now();
        let state = state.clone();

        let stream = device
            .build_input_stream(
                &config,
                move |data: &[f32], _: &cpal::InputCallbackInfo| {
                    if !state.listening.load(Ordering::Relaxed) {
                        return;
                    }
                    let samples: Vec<i16> = data.iter().map(|&s| f32_to_i16(s)).collect();
                    let timestamp_ms = start_instant.elapsed().as_millis() as u64;
                    let chunk = AudioChunk {
                        samples,
                        sample_rate,
                        channels,
                        timestamp_ms,
                    };

                    let rms = compute_rms(data);
                    *state.last_rms.lock() = rms;

                    if tx.try_send(chunk).is_err() {
                        state.dropped.fetch_add(1, Ordering::Relaxed);
                    } else {
                        state.captured.fetch_add(1, Ordering::Relaxed);
                    }
                },
                |err| {
                    tracing::error!("audio stream error: {err}");
                },
                None,
            )
            .map_err(|e| AppError::Audio {
                msg: format!("failed to build stream: {e}"),
            })?;

        Ok(stream)
    }

    fn spawn_consumer_thread(
        state: &Arc<SharedState>,
        rx: Receiver<AudioChunk>,
        mut on_audio: Box<dyn FnMut(AudioChunk) + Send + 'static>,
    ) -> AppResult<()> {
        let state = state.clone();
        std::thread::Builder::new()
            .name("audio-consumer".into())
            .spawn(move || {
                while state.listening.load(Ordering::Relaxed) {
                    match rx.recv_timeout(std::time::Duration::from_millis(50)) {
                        Ok(chunk) => on_audio(chunk),
                        Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
                        Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
                    }
                }
                tracing::debug!(
                    captured = state.captured.load(Ordering::Relaxed),
                    dropped = state.dropped.load(Ordering::Relaxed),
                    "audio consumer thread exiting"
                );
            })
            .map_err(|e| AppError::Audio {
                msg: format!("failed to spawn audio consumer thread: {e}"),
            })?;
        Ok(())
    }
}

impl AudioCapture for CpalAudioCapture {
    fn start(&mut self, on_audio: Box<dyn FnMut(AudioChunk) + Send + 'static>) -> AppResult<()> {
        if self.state.listening.load(Ordering::SeqCst) {
            return Err(AppError::Audio {
                msg: "already listening".into(),
            });
        }

        let (tx, rx) = bounded(CHANNEL_CAPACITY);
        let stream = if let Some(ref name) = self.selected_device_name {
            Self::open_stream_for_device(&self.state, tx, name)?
        } else {
            Self::open_stream(&self.state, tx)?
        };

        stream.play().map_err(|e| AppError::Audio {
            msg: format!("failed to start stream playback: {e}"),
        })?;

        *self.state.stream.lock() = Some(stream);
        *self.rx.lock() = Some(rx.clone());

        Self::spawn_consumer_thread(&self.state, rx, on_audio)?;

        self.state.listening.store(true, Ordering::SeqCst);
        tracing::info!("audio capture started");
        Ok(())
    }

    fn stop(&mut self) -> AppResult<()> {
        if self.state.stream.lock().take().is_some() {
            self.state.listening.store(false, Ordering::SeqCst);
            *self.rx.lock() = None;
            tracing::info!("audio capture stopped");
        }
        Ok(())
    }

    fn set_device(&mut self, device: Option<u32>) -> AppResult<()> {
        let was_listening = self.state.listening.load(Ordering::SeqCst);

        self.apply_device_selection(device)?;

        if was_listening {
            let (tx, rx) = bounded(CHANNEL_CAPACITY);
            let new_stream = match self.find_device_and_open_stream(tx) {
                Ok(s) => s,
                Err(e) => {
                    tracing::warn!("failed to open stream on new device: {e}");
                    return Err(e);
                }
            };

            new_stream.play().map_err(|e| AppError::Audio {
                msg: format!("failed to start stream on new device: {e}"),
            })?;

            let old_stream = self.state.stream.lock().replace(new_stream);
            drop(old_stream);
            *self.rx.lock() = Some(rx.clone());

            Self::spawn_consumer_thread(&self.state, rx, Box::new(|_chunk| {}))?;

            tracing::info!("device switched while listening, stream restarted");
        }

        Ok(())
    }

    fn list_devices(&self) -> AppResult<Vec<AudioDevice>> {
        let host = cpal::default_host();
        let default_desc = host
            .default_input_device()
            .and_then(|d| d.description().ok())
            .map(|d| d.to_string());

        host.input_devices()
            .map_err(|e| AppError::Audio {
                msg: format!("failed to enumerate devices: {e}"),
            })?
            .enumerate()
            .map(|(i, d)| {
                let name = d
                    .description()
                    .map(|desc| desc.to_string())
                    .unwrap_or_else(|_| "<unknown>".into());
                let is_default = default_desc.as_ref() == Some(&name);
                Ok(AudioDevice {
                    id: i.to_string(),
                    name,
                    is_default,
                })
            })
            .collect()
    }

    fn is_listening(&self) -> bool {
        self.state.listening.load(Ordering::SeqCst)
    }

    fn metrics(&self) -> AudioCaptureMetrics {
        AudioCaptureMetrics {
            captured: self.state.captured.load(Ordering::Relaxed),
            dropped: self.state.dropped.load(Ordering::Relaxed),
            last_rms: *self.state.last_rms.lock(),
        }
    }
}

impl CpalAudioCapture {
    fn apply_device_selection(&mut self, device: Option<u32>) -> AppResult<()> {
        let host = cpal::default_host();
        match device {
            Some(id) => {
                let dev = host
                    .input_devices()
                    .map_err(|e| AppError::Audio {
                        msg: format!("failed to enumerate devices: {e}"),
                    })?
                    .nth(id as usize)
                    .ok_or_else(|| AppError::Audio {
                        msg: format!("device index out of range: {id}"),
                    })?;
                let desc = dev.description().map_err(|e| AppError::Audio {
                    msg: format!("failed to get device description: {e}"),
                })?;
                tracing::info!(device_id = id, name = %desc, "selected audio device");
                self.selected_device_name = Some(desc.to_string());
            }
            None => {
                self.selected_device_name = None;
            }
        }
        Ok(())
    }

    fn find_device_and_open_stream(&self, tx: Sender<AudioChunk>) -> AppResult<cpal::Stream> {
        if let Some(ref name) = self.selected_device_name {
            Self::open_stream_for_device(&self.state, tx, name)
        } else {
            Self::open_stream(&self.state, tx)
        }
    }
}

fn compute_rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum: f32 = samples.iter().map(|&s| s * s).sum();
    (sum / samples.len() as f32).sqrt()
}

pub fn f32_to_i16(sample: f32) -> i16 {
    (sample.clamp(-1.0, 1.0) * i16::MAX as f32) as i16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn f32_to_i16_zero() {
        assert_eq!(f32_to_i16(0.0), 0);
    }

    #[test]
    fn f32_to_i16_max() {
        assert_eq!(f32_to_i16(1.0), i16::MAX);
    }

    #[test]
    fn f32_to_i16_min() {
        assert_eq!(f32_to_i16(-1.0), -i16::MAX);
    }

    #[test]
    fn f32_to_i16_clips_above_one() {
        assert_eq!(f32_to_i16(2.0), i16::MAX);
    }

    #[test]
    fn f32_to_i16_clips_below_minus_one() {
        assert_eq!(f32_to_i16(-2.0), -i16::MAX);
    }

    #[test]
    fn f32_to_i16_half_positive() {
        let expected = (i16::MAX as f32 * 0.5) as i16;
        let actual = f32_to_i16(0.5);
        assert!(
            (actual - expected).unsigned_abs() <= 1,
            "expected ~{expected}, got {actual}"
        );
    }

    #[test]
    fn f32_to_i16_half_negative() {
        let expected = (i16::MIN as f32 * 0.5) as i16;
        let actual = f32_to_i16(-0.5);
        assert!(
            (actual - expected).unsigned_abs() <= 1,
            "expected ~{expected}, got {actual}"
        );
    }

    #[test]
    fn f32_to_i16_tiny_value() {
        let result = f32_to_i16(1e-6);
        assert!(result.abs() <= 1);
    }

    #[test]
    fn compute_rms_silence() {
        assert_eq!(compute_rms(&[0.0; 100]), 0.0);
    }

    #[test]
    fn compute_rms_known_value() {
        let rms = compute_rms(&[1.0, -1.0, 1.0, -1.0]);
        assert!((rms - 1.0).abs() < 1e-6);
    }

    #[test]
    fn compute_rms_empty() {
        assert_eq!(compute_rms(&[]), 0.0);
    }

    #[test]
    fn new_capture_is_not_listening() {
        let capture = CpalAudioCapture::new();
        assert!(!capture.is_listening());
    }

    #[test]
    fn new_capture_metrics_are_zero() {
        let capture = CpalAudioCapture::new();
        let m = capture.metrics();
        assert_eq!(m.captured, 0);
        assert_eq!(m.dropped, 0);
        assert_eq!(m.last_rms, 0.0);
    }

    #[test]
    fn list_devices_does_not_panic() {
        let capture = CpalAudioCapture::new();
        let _ = capture.list_devices();
    }

    #[test]
    fn stop_when_not_listening_is_ok() {
        let mut capture = CpalAudioCapture::new();
        assert!(capture.stop().is_ok());
    }

    #[test]
    #[ignore]
    fn smoke_start_stop() {
        let mut capture = CpalAudioCapture::new();
        capture
            .start(Box::new(|_chunk| {}))
            .expect("start should succeed with a real device");
        assert!(capture.is_listening());
        capture.stop().expect("stop should succeed");
        assert!(!capture.is_listening());
    }

    #[test]
    #[ignore]
    fn smoke_callback_receives_nonempty_chunks() {
        let count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let count_clone = count.clone();

        let mut capture = CpalAudioCapture::new();
        capture
            .start(Box::new(move |chunk| {
                if !chunk.samples.is_empty() {
                    count_clone.fetch_add(1, Ordering::SeqCst);
                }
            }))
            .expect("start should succeed");

        std::thread::sleep(std::time::Duration::from_millis(300));
        capture.stop().expect("stop should succeed");

        assert!(
            count.load(Ordering::SeqCst) > 0,
            "expected at least one non-empty audio chunk"
        );
    }

    #[test]
    #[ignore]
    fn metrics_captured_increases() {
        let mut capture = CpalAudioCapture::new();
        capture
            .start(Box::new(|_chunk| {}))
            .expect("start should succeed");

        std::thread::sleep(std::time::Duration::from_millis(300));
        let m = capture.metrics();
        capture.stop().expect("stop should succeed");

        assert!(m.captured > 0, "expected captured > 0, got {}", m.captured);
    }

    #[test]
    #[ignore]
    fn set_device_continues_capture() {
        let mut capture = CpalAudioCapture::new();
        capture
            .start(Box::new(|_chunk| {}))
            .expect("start should succeed");

        let devices = capture.list_devices().expect("list_devices should work");
        if devices.len() > 1 {
            capture
                .set_device(Some(0))
                .expect("set_device should succeed");
            assert!(capture.is_listening());

            std::thread::sleep(std::time::Duration::from_millis(200));
            let m = capture.metrics();
            assert!(m.captured > 0);
        }

        capture.stop().expect("stop should succeed");
        assert!(!capture.is_listening());
    }

    #[test]
    fn metrics_thread_safety() {
        let captured = Arc::new(AtomicU64::new(0));
        let dropped = Arc::new(AtomicU64::new(0));

        let handles: Vec<_> = (0..4)
            .map(|_| {
                let c = captured.clone();
                let d = dropped.clone();
                std::thread::spawn(move || {
                    for i in 0..10_000 {
                        if i % 3 == 0 {
                            d.fetch_add(1, Ordering::Relaxed);
                        } else {
                            c.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                })
            })
            .collect();

        for h in handles {
            h.join().unwrap();
        }

        let c = captured.load(Ordering::Relaxed);
        let d = dropped.load(Ordering::Relaxed);
        assert_eq!(c + d, 40_000);
    }
}
