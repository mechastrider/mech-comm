use std::sync::{Arc, Mutex};

use mech_comm_domain::AppResult;

use crate::ports::{AudioCapture, SttEngine, VoiceActivityDetector};

pub struct StartListeningUseCase {
    audio: Arc<Mutex<dyn AudioCapture>>,
    vad: Arc<Mutex<dyn VoiceActivityDetector>>,
    stt: Arc<Mutex<dyn SttEngine>>,
}

impl StartListeningUseCase {
    pub fn new(
        audio: Arc<Mutex<dyn AudioCapture>>,
        vad: Arc<Mutex<dyn VoiceActivityDetector>>,
        stt: Arc<Mutex<dyn SttEngine>>,
    ) -> Self {
        Self { audio, vad, stt }
    }

    pub fn execute(&self) -> AppResult<()> {
        {
            let mut vad = self
                .vad
                .lock()
                .map_err(|e| mech_comm_domain::AppError::Other {
                    message: format!("vad lock poisoned: {e}"),
                })?;
            vad.reset();
        }
        {
            let mut stt = self
                .stt
                .lock()
                .map_err(|e| mech_comm_domain::AppError::Other {
                    message: format!("stt lock poisoned: {e}"),
                })?;
            stt.start_streaming(Box::new(|_result| {}))?;
        }
        {
            let mut audio = self
                .audio
                .lock()
                .map_err(|e| mech_comm_domain::AppError::Other {
                    message: format!("audio lock poisoned: {e}"),
                })?;
            audio.start(Box::new(|_chunk| {}))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mech_comm_domain::{AudioCaptureMetrics, AudioChunk, RecognitionResult, VadResult};
    use std::sync::atomic::{AtomicBool, Ordering};

    struct FakeAudioCapture {
        started: AtomicBool,
    }

    impl FakeAudioCapture {
        fn new() -> Self {
            Self {
                started: AtomicBool::new(false),
            }
        }
    }

    impl AudioCapture for FakeAudioCapture {
        fn start(
            &mut self,
            _on_audio: Box<dyn FnMut(AudioChunk) + Send + 'static>,
        ) -> AppResult<()> {
            self.started.store(true, Ordering::SeqCst);
            Ok(())
        }
        fn stop(&mut self) -> AppResult<()> {
            self.started.store(false, Ordering::SeqCst);
            Ok(())
        }
        fn set_device(&mut self, _device: Option<u32>) -> AppResult<()> {
            Ok(())
        }
        fn list_devices(&self) -> AppResult<Vec<mech_comm_domain::AudioDevice>> {
            Ok(vec![])
        }
        fn is_listening(&self) -> bool {
            self.started.load(Ordering::SeqCst)
        }
        fn metrics(&self) -> AudioCaptureMetrics {
            AudioCaptureMetrics::default()
        }
    }

    struct FakeVad {
        reset_called: AtomicBool,
    }

    impl FakeVad {
        fn new() -> Self {
            Self {
                reset_called: AtomicBool::new(false),
            }
        }
        fn was_reset(&self) -> bool {
            self.reset_called.load(Ordering::SeqCst)
        }
    }

    impl VoiceActivityDetector for FakeVad {
        fn process_chunk(&mut self, _chunk: &AudioChunk) -> VadResult {
            VadResult::Silence
        }
        fn reset(&mut self) {
            self.reset_called.store(true, Ordering::SeqCst);
        }
    }

    struct FakeSttEngine {
        streaming: AtomicBool,
    }

    impl FakeSttEngine {
        fn new() -> Self {
            Self {
                streaming: AtomicBool::new(false),
            }
        }
    }

    impl SttEngine for FakeSttEngine {
        fn start_streaming(
            &mut self,
            _on_result: Box<dyn FnMut(RecognitionResult) + Send + 'static>,
        ) -> AppResult<()> {
            self.streaming.store(true, Ordering::SeqCst);
            Ok(())
        }
        fn process_audio(&mut self, _chunk: AudioChunk) -> AppResult<()> {
            Ok(())
        }
        fn finalize_utterance(&mut self) -> AppResult<()> {
            Ok(())
        }
        fn stop_streaming(&mut self) -> AppResult<()> {
            self.streaming.store(false, Ordering::SeqCst);
            Ok(())
        }
        fn is_streaming(&self) -> bool {
            self.streaming.load(Ordering::SeqCst)
        }
    }

    #[test]
    fn start_listening_calls_audio_start_and_stt_start_streaming() {
        let audio: Arc<Mutex<dyn AudioCapture>> = Arc::new(Mutex::new(FakeAudioCapture::new()));
        let vad: Arc<Mutex<dyn VoiceActivityDetector>> = Arc::new(Mutex::new(FakeVad::new()));
        let stt: Arc<Mutex<dyn SttEngine>> = Arc::new(Mutex::new(FakeSttEngine::new()));

        let uc = StartListeningUseCase::new(audio.clone(), vad, stt.clone());
        uc.execute().unwrap();

        assert!(audio.lock().unwrap().is_listening());
        assert!(stt.lock().unwrap().is_streaming());
    }

    #[test]
    fn start_listening_resets_vad() {
        let audio: Arc<Mutex<dyn AudioCapture>> = Arc::new(Mutex::new(FakeAudioCapture::new()));
        let vad = Arc::new(Mutex::new(FakeVad::new()));
        let stt: Arc<Mutex<dyn SttEngine>> = Arc::new(Mutex::new(FakeSttEngine::new()));

        let uc = StartListeningUseCase::new(audio, vad.clone(), stt);
        uc.execute().unwrap();

        assert!(vad.lock().unwrap().was_reset());
    }
}
