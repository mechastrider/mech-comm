use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use crossbeam_channel::{bounded, Receiver, Sender};
use mech_comm_application::dto::DiagnosticEvent;
use mech_comm_application::ports::{AudioCapture, NoopRuntimeDiagnostics, RuntimeDiagnostics};
use mech_comm_domain::{AppError, AppResult, AudioCaptureMetrics, AudioChunk, AudioDevice};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;

const TARGET_SAMPLE_RATE: u32 = 16000;
const CHANNEL_CAPACITY: usize = 200;

type AudioCallback = Box<dyn FnMut(AudioChunk) + Send + 'static>;
type SharedAudioCallback = Arc<parking_lot::Mutex<Option<AudioCallback>>>;

struct ResolvedCapture {
    config: cpal::StreamConfig,
    sample_format: cpal::SampleFormat,
}

fn pick_rate_in_range(
    c: &cpal::SupportedStreamConfigRange,
    target: cpal::SampleRate,
) -> cpal::SampleRate {
    target.clamp(c.min_sample_rate(), c.max_sample_rate())
}

fn score_input_config(channels: u16, fmt: cpal::SampleFormat, rate: cpal::SampleRate) -> i32 {
    let mut score: i32 = 0;
    match channels {
        1 => score += 500,
        2 => score += 200,
        _ => score += 50,
    }
    if fmt == cpal::SampleFormat::F32 {
        score += 50;
    }
    if rate == TARGET_SAMPLE_RATE {
        score += 1000;
    }
    score -= ((rate as i32) - (TARGET_SAMPLE_RATE as i32)).abs() / 50;
    score
}

fn resolve_capture_config(device: &cpal::Device) -> AppResult<ResolvedCapture> {
    let supported: Vec<_> = device
        .supported_input_configs()
        .map_err(|e| AppError::Audio {
            msg: format!("failed to query supported configs: {e}"),
        })?
        .collect();

    if supported.is_empty() {
        return Err(AppError::Audio {
            msg: "no supported input configurations for device".into(),
        });
    }

    let mut best: Option<(ResolvedCapture, i32)> = None;
    for c in supported {
        let fmt = c.sample_format();
        if !matches!(fmt, cpal::SampleFormat::F32 | cpal::SampleFormat::I16) {
            continue;
        }
        let rate = pick_rate_in_range(&c, TARGET_SAMPLE_RATE);
        let score = score_input_config(c.channels(), fmt, rate);
        let candidate = ResolvedCapture {
            config: c.with_sample_rate(rate).config(),
            sample_format: fmt,
        };
        match &best {
            None => best = Some((candidate, score)),
            Some((_, s0)) if score > *s0 => best = Some((candidate, score)),
            _ => {}
        }
    }

    best.map(|(c, _)| c).ok_or_else(|| AppError::Audio {
        msg: "device does not support f32 or i16 PCM input (needed for capture)".into(),
    })
}

fn trim_to_full_frames(data_len: usize, channels: usize) -> usize {
    if channels == 0 {
        return 0;
    }
    (data_len / channels) * channels
}

fn interleaved_to_mono_f32(data: &[f32], channels: usize) -> Vec<f32> {
    let len = trim_to_full_frames(data.len(), channels);
    let data = &data[..len];
    if channels <= 1 || data.is_empty() {
        return data.to_vec();
    }
    let frames = data.len() / channels;
    let mut out = Vec::with_capacity(frames);
    for i in 0..frames {
        let base = i * channels;
        let sum: f32 = data[base..base + channels].iter().sum();
        out.push(sum / channels as f32);
    }
    out
}

fn interleaved_to_mono_f32_from_i16(data: &[i16], channels: usize) -> Vec<f32> {
    const SCALE: f32 = 32768.0;
    let len = trim_to_full_frames(data.len(), channels);
    let data = &data[..len];
    if data.is_empty() {
        return Vec::new();
    }
    if channels <= 1 {
        return data.iter().map(|&s| s as f32 / SCALE).collect();
    }
    let frames = data.len() / channels;
    let mut out = Vec::with_capacity(frames);
    for i in 0..frames {
        let base = i * channels;
        let sum: f32 = data[base..base + channels].iter().map(|&s| s as f32).sum();
        out.push((sum / channels as f32) / SCALE);
    }
    out
}

fn resample_linear_f32(input: &[f32], from_rate: u32, to_rate: u32) -> Vec<f32> {
    if input.is_empty() || from_rate == 0 || to_rate == 0 {
        return Vec::new();
    }
    if from_rate == to_rate {
        return input.to_vec();
    }
    let out_len = ((input.len() as u64 * to_rate as u64).div_ceil(from_rate as u64)) as usize;
    let mut out = Vec::with_capacity(out_len);
    for j in 0..out_len {
        let src_pos = (j as f64 * from_rate as f64) / to_rate as f64;
        let i0 = src_pos.floor() as usize;
        let frac = (src_pos - i0 as f64) as f32;
        let s0 = *input.get(i0).unwrap_or(&0.0);
        let s1 = *input.get(i0 + 1).unwrap_or(&s0);
        out.push(s0 + frac * (s1 - s0));
    }
    out
}

fn process_capture_f32(data: &[f32], channels: usize, in_rate: u32) -> (Vec<i16>, f32) {
    let mono = interleaved_to_mono_f32(data, channels);
    let resampled = resample_linear_f32(&mono, in_rate, TARGET_SAMPLE_RATE);
    let rms = compute_rms(&resampled);
    let samples = resampled.iter().map(|&s| f32_to_i16(s)).collect();
    (samples, rms)
}

fn process_capture_i16(data: &[i16], channels: usize, in_rate: u32) -> (Vec<i16>, f32) {
    let mono = interleaved_to_mono_f32_from_i16(data, channels);
    let resampled = resample_linear_f32(&mono, in_rate, TARGET_SAMPLE_RATE);
    let rms = compute_rms(&resampled);
    let samples = resampled.iter().map(|&s| f32_to_i16(s)).collect();
    (samples, rms)
}

struct SharedState {
    stream: parking_lot::Mutex<Option<cpal::Stream>>,
    listening: AtomicBool,
    captured: AtomicU64,
    dropped: AtomicU64,
    queue_depth: AtomicUsize,
    queue_high_water: AtomicUsize,
    last_rms: parking_lot::Mutex<f32>,
    diagnostics: Arc<dyn RuntimeDiagnostics>,
}

fn record_queue_metrics(state: &SharedState, depth: usize) {
    state.queue_depth.store(depth, Ordering::Relaxed);
    state.queue_high_water.fetch_max(depth, Ordering::Relaxed);
    state.diagnostics.try_record(DiagnosticEvent::AudioQueue {
        captured: state.captured.load(Ordering::Relaxed),
        dropped: state.dropped.load(Ordering::Relaxed),
        depth,
        high_water: state.queue_high_water.load(Ordering::Relaxed),
        capacity: CHANNEL_CAPACITY,
    });
}

pub struct CpalAudioCapture {
    state: Arc<SharedState>,
    selected_device_name: Option<String>,
    rx: parking_lot::Mutex<Option<Receiver<AudioChunk>>>,
    on_audio: SharedAudioCallback,
}

impl Default for CpalAudioCapture {
    fn default() -> Self {
        Self::new()
    }
}

impl CpalAudioCapture {
    pub fn new() -> Self {
        Self::new_with_diagnostics(Arc::new(NoopRuntimeDiagnostics))
    }

    pub fn new_with_diagnostics(diagnostics: Arc<dyn RuntimeDiagnostics>) -> Self {
        Self {
            state: Arc::new(SharedState {
                stream: parking_lot::Mutex::new(None),
                listening: AtomicBool::new(false),
                captured: AtomicU64::new(0),
                dropped: AtomicU64::new(0),
                queue_depth: AtomicUsize::new(0),
                queue_high_water: AtomicUsize::new(0),
                last_rms: parking_lot::Mutex::new(0.0),
                diagnostics,
            }),
            selected_device_name: None,
            rx: parking_lot::Mutex::new(None),
            on_audio: Arc::new(parking_lot::Mutex::new(None)),
        }
    }

    pub fn receiver(&self) -> Option<Receiver<AudioChunk>> {
        self.rx.lock().clone()
    }

    fn open_stream_on_device(
        device: &cpal::Device,
        state: &Arc<SharedState>,
        tx: Sender<AudioChunk>,
    ) -> AppResult<cpal::Stream> {
        let resolved = resolve_capture_config(device)?;
        let in_rate = resolved.config.sample_rate;
        let ch = resolved.config.channels as usize;

        tracing::info!(
            device_in_hz = in_rate,
            device_channels = ch,
            pcm = ?resolved.sample_format,
            output_hz = TARGET_SAMPLE_RATE,
            output_channels = 1_u16,
            "audio capture stream (host format → 16 kHz mono)"
        );

        let start_instant = Instant::now();
        let state = state.clone();

        let stream = match resolved.sample_format {
            cpal::SampleFormat::F32 => device.build_input_stream(
                &resolved.config,
                move |data: &[f32], _: &cpal::InputCallbackInfo| {
                    if !state.listening.load(Ordering::Relaxed) {
                        return;
                    }
                    let (samples, rms) = process_capture_f32(data, ch, in_rate);
                    if samples.is_empty() {
                        return;
                    }
                    let timestamp_ms = start_instant.elapsed().as_millis() as u64;
                    let chunk = AudioChunk {
                        samples,
                        sample_rate: TARGET_SAMPLE_RATE,
                        channels: 1,
                        timestamp_ms,
                    };
                    *state.last_rms.lock() = rms;
                    if tx.try_send(chunk).is_err() {
                        state.dropped.fetch_add(1, Ordering::Relaxed);
                    } else {
                        state.captured.fetch_add(1, Ordering::Relaxed);
                    }
                    record_queue_metrics(&state, tx.len());
                },
                |err| {
                    tracing::error!("audio stream error: {err}");
                },
                None,
            ),
            cpal::SampleFormat::I16 => device.build_input_stream(
                &resolved.config,
                move |data: &[i16], _: &cpal::InputCallbackInfo| {
                    if !state.listening.load(Ordering::Relaxed) {
                        return;
                    }
                    let (samples, rms) = process_capture_i16(data, ch, in_rate);
                    if samples.is_empty() {
                        return;
                    }
                    let timestamp_ms = start_instant.elapsed().as_millis() as u64;
                    let chunk = AudioChunk {
                        samples,
                        sample_rate: TARGET_SAMPLE_RATE,
                        channels: 1,
                        timestamp_ms,
                    };
                    *state.last_rms.lock() = rms;
                    if tx.try_send(chunk).is_err() {
                        state.dropped.fetch_add(1, Ordering::Relaxed);
                    } else {
                        state.captured.fetch_add(1, Ordering::Relaxed);
                    }
                    record_queue_metrics(&state, tx.len());
                },
                |err| {
                    tracing::error!("audio stream error: {err}");
                },
                None,
            ),
            _ => {
                return Err(AppError::Audio {
                    msg: "unsupported PCM format after resolution".into(),
                });
            }
        }
        .map_err(|e| AppError::Audio {
            msg: format!("failed to build stream: {e}"),
        })?;

        Ok(stream)
    }

    fn open_stream(state: &Arc<SharedState>, tx: Sender<AudioChunk>) -> AppResult<cpal::Stream> {
        let host = cpal::default_host();
        let device = host.default_input_device().ok_or_else(|| AppError::Audio {
            msg: "no default input device available".into(),
        })?;
        Self::open_stream_on_device(&device, state, tx)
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
        Self::open_stream_on_device(&device, state, tx)
    }

    fn spawn_consumer_thread(
        state: &Arc<SharedState>,
        rx: Receiver<AudioChunk>,
        on_audio: SharedAudioCallback,
    ) -> AppResult<()> {
        let state = state.clone();
        std::thread::Builder::new()
            .name("audio-consumer".into())
            .spawn(move || {
                while state.listening.load(Ordering::Relaxed) {
                    match rx.recv_timeout(std::time::Duration::from_millis(50)) {
                        Ok(chunk) => {
                            state.queue_depth.store(rx.len(), Ordering::Relaxed);
                            if let Some(cb) = on_audio.lock().as_mut() {
                                cb(chunk);
                            }
                        }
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
        *self.on_audio.lock() = Some(on_audio);

        Self::spawn_consumer_thread(&self.state, rx, self.on_audio.clone())?;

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

            Self::spawn_consumer_thread(&self.state, rx, self.on_audio.clone())?;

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
            queue_depth: self.state.queue_depth.load(Ordering::Relaxed),
            queue_high_water: self.state.queue_high_water.load(Ordering::Relaxed),
            queue_capacity: CHANNEL_CAPACITY,
        }
    }

    fn active_input_label(&self) -> String {
        if let Some(name) = &self.selected_device_name {
            return name.clone();
        }
        let host = cpal::default_host();
        host.default_input_device()
            .and_then(|d| d.description().ok())
            .map(|d| d.to_string())
            .unwrap_or_else(|| "default input (no device name)".into())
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
    fn resample_linear_identity() {
        let v = vec![0.5f32, -0.25, 0.0];
        let out = resample_linear_f32(&v, 16000, 16000);
        assert_eq!(out, v);
    }

    #[test]
    fn resample_linear_downsample_48k_to_16k_count() {
        let input = vec![1.0f32; 4800];
        let out = resample_linear_f32(&input, 48000, 16000);
        assert_eq!(out.len(), 1600);
    }

    #[test]
    fn interleaved_stereo_to_mono_f32() {
        let data = vec![1.0f32, -1.0f32, 0.5f32, 0.5f32];
        let m = interleaved_to_mono_f32(&data, 2);
        assert_eq!(m.len(), 2);
        assert!((m[0] - 0.0).abs() < 1e-6);
        assert!((m[1] - 0.5).abs() < 1e-6);
    }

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
        let received = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let received_cb = received.clone();

        let mut capture = CpalAudioCapture::new();
        capture
            .start(Box::new(move |_chunk| {
                received_cb.fetch_add(1, Ordering::SeqCst);
            }))
            .expect("start should succeed");

        let devices = capture.list_devices().expect("list_devices should work");
        if devices.len() > 1 {
            capture
                .set_device(Some(0))
                .expect("set_device should succeed");
            assert!(capture.is_listening());

            let before = received.load(Ordering::SeqCst);
            std::thread::sleep(std::time::Duration::from_millis(200));
            let after = received.load(Ordering::SeqCst);
            assert!(
                after > before,
                "callback must keep receiving chunks after device switch (before={before}, after={after})"
            );
        }

        capture.stop().expect("stop should succeed");
        assert!(!capture.is_listening());
    }

    #[test]
    fn consumer_reuses_shared_callback_across_respawn() {
        use crossbeam_channel::bounded;
        use std::sync::atomic::AtomicUsize;

        let state = Arc::new(SharedState {
            stream: parking_lot::Mutex::new(None),
            listening: AtomicBool::new(true),
            captured: AtomicU64::new(0),
            dropped: AtomicU64::new(0),
            queue_depth: AtomicUsize::new(0),
            queue_high_water: AtomicUsize::new(0),
            last_rms: parking_lot::Mutex::new(0.0),
            diagnostics: Arc::new(NoopRuntimeDiagnostics),
        });

        let received = Arc::new(AtomicUsize::new(0));
        let received_cb = received.clone();
        let on_audio: SharedAudioCallback = Arc::new(parking_lot::Mutex::new(Some(Box::new(
            move |_chunk: AudioChunk| {
                received_cb.fetch_add(1, Ordering::SeqCst);
            },
        ))));

        let make_chunk = || AudioChunk {
            samples: vec![0i16; 512],
            sample_rate: TARGET_SAMPLE_RATE,
            channels: 1,
            timestamp_ms: 0,
        };

        let (tx1, rx1) = bounded::<AudioChunk>(8);
        CpalAudioCapture::spawn_consumer_thread(&state, rx1, on_audio.clone()).unwrap();
        tx1.send(make_chunk()).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(
            received.load(Ordering::SeqCst) >= 1,
            "callback should fire on first stream"
        );

        drop(tx1);
        let (tx2, rx2) = bounded::<AudioChunk>(8);
        CpalAudioCapture::spawn_consumer_thread(&state, rx2, on_audio.clone()).unwrap();
        tx2.send(make_chunk()).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(
            received.load(Ordering::SeqCst) >= 2,
            "callback must still fire after respawn"
        );

        state.listening.store(false, Ordering::SeqCst);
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
