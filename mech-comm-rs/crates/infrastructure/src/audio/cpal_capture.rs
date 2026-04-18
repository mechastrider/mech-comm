use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use mech_comm_application::ports::AudioCapture;
use mech_comm_domain::{AppError, AppResult, AudioChunk, AudioDevice};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

const TARGET_SAMPLE_RATE: u32 = 16000;
const TARGET_CHANNELS: u16 = 1;

pub struct CpalAudioCapture {
    stream: Option<cpal::Stream>,
    selected_device_name: Option<String>,
    listening: Arc<AtomicBool>,
}

impl Default for CpalAudioCapture {
    fn default() -> Self {
        Self::new()
    }
}

impl CpalAudioCapture {
    pub fn new() -> Self {
        Self {
            stream: None,
            selected_device_name: None,
            listening: Arc::new(AtomicBool::new(false)),
        }
    }

    fn find_device(&self) -> AppResult<cpal::Device> {
        let host = cpal::default_host();
        if let Some(ref name) = self.selected_device_name {
            let device = host
                .input_devices()
                .map_err(|e| AppError::Audio {
                    msg: format!("failed to enumerate devices: {e}"),
                })?
                .find(|d| {
                    d.description()
                        .map(|n| n.to_string() == *name)
                        .unwrap_or(false)
                })
                .ok_or_else(|| AppError::Audio {
                    msg: format!("device not found: {name}"),
                })?;
            return Ok(device);
        }
        host.default_input_device().ok_or_else(|| AppError::Audio {
            msg: "no default input device available".into(),
        })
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
}

impl AudioCapture for CpalAudioCapture {
    fn start(&mut self, on_audio: Box<dyn FnMut(AudioChunk) + Send + 'static>) -> AppResult<()> {
        if self.listening.load(Ordering::SeqCst) {
            return Err(AppError::Audio {
                msg: "already listening".into(),
            });
        }

        let device = self.find_device()?;
        let config = Self::build_stream_config(&device)?;
        let sample_rate = config.sample_rate;
        let channels = config.channels;
        let start_instant = Instant::now();
        let on_audio = Mutex::new(on_audio);
        let listening = self.listening.clone();

        let stream = device
            .build_input_stream(
                &config,
                move |data: &[f32], _: &cpal::InputCallbackInfo| {
                    if !listening.load(Ordering::SeqCst) {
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
                    if let Ok(mut cb) = on_audio.lock() {
                        cb(chunk);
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

        stream.play().map_err(|e| AppError::Audio {
            msg: format!("failed to start stream playback: {e}"),
        })?;

        self.stream = Some(stream);
        self.listening.store(true, Ordering::SeqCst);
        tracing::info!(sample_rate, channels, "audio capture started");
        Ok(())
    }

    fn stop(&mut self) -> AppResult<()> {
        if self.stream.take().is_some() {
            self.listening.store(false, Ordering::SeqCst);
            tracing::info!("audio capture stopped");
        }
        Ok(())
    }

    fn set_device(&mut self, device: Option<u32>) -> AppResult<()> {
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
        self.listening.load(Ordering::SeqCst)
    }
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
    fn new_capture_is_not_listening() {
        let capture = CpalAudioCapture::new();
        assert!(!capture.is_listening());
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
}
