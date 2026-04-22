use std::sync::{Arc, Mutex};

use mech_comm_domain::AppResult;

use crate::dto::PipelineEvent;
use crate::ports::{AudioCapture, EventSink, SttEngine};

pub struct StopListeningUseCase {
    audio: Arc<Mutex<dyn AudioCapture>>,
    stt: Arc<Mutex<Box<dyn SttEngine>>>,
    sink: Arc<dyn EventSink>,
}

impl StopListeningUseCase {
    pub fn new(
        audio: Arc<Mutex<dyn AudioCapture>>,
        stt: Arc<Mutex<Box<dyn SttEngine>>>,
        sink: Arc<dyn EventSink>,
    ) -> Self {
        Self { audio, stt, sink }
    }

    pub fn execute(&self) -> AppResult<()> {
        let was_listening = self
            .audio
            .lock()
            .map_err(|e| mech_comm_domain::AppError::Other {
                message: format!("audio lock poisoned: {e}"),
            })?
            .is_listening();
        {
            let mut stt = self
                .stt
                .lock()
                .map_err(|e| mech_comm_domain::AppError::Other {
                    message: format!("stt lock poisoned: {e}"),
                })?;
            stt.stop_streaming()?;
        }
        {
            let mut audio = self
                .audio
                .lock()
                .map_err(|e| mech_comm_domain::AppError::Other {
                    message: format!("audio lock poisoned: {e}"),
                })?;
            audio.stop()?;
        }
        if was_listening {
            self.sink.emit(PipelineEvent::AudioStopped);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mech_comm_domain::{AudioCaptureMetrics, AudioChunk, RecognitionResult};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Mutex;

    struct VecSink {
        events: Mutex<Vec<PipelineEvent>>,
    }

    impl VecSink {
        fn new() -> Arc<Self> {
            Arc::new(Self {
                events: Mutex::new(Vec::new()),
            })
        }

        fn events(&self) -> Vec<PipelineEvent> {
            self.events.lock().unwrap().clone()
        }
    }

    impl EventSink for VecSink {
        fn emit(&self, event: PipelineEvent) {
            self.events.lock().unwrap().push(event);
        }
    }

    struct FakeAudioCapture {
        started: AtomicBool,
    }

    impl FakeAudioCapture {
        fn new_started() -> Self {
            Self {
                started: AtomicBool::new(true),
            }
        }

        fn new_idle() -> Self {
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

    struct FakeSttEngine {
        streaming: AtomicBool,
    }

    impl FakeSttEngine {
        fn new_streaming() -> Self {
            Self {
                streaming: AtomicBool::new(true),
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

    fn make_audio_started() -> Arc<Mutex<dyn AudioCapture>> {
        Arc::new(Mutex::new(FakeAudioCapture::new_started()))
    }

    fn make_stt_streaming() -> Arc<Mutex<Box<dyn SttEngine>>> {
        Arc::new(Mutex::new(Box::new(FakeSttEngine::new_streaming())))
    }

    #[test]
    fn stop_listening_calls_audio_stop_and_stt_stop_streaming() {
        let audio = make_audio_started();
        let stt = make_stt_streaming();
        let sink = VecSink::new();

        let uc = StopListeningUseCase::new(audio.clone(), stt.clone(), sink.clone());
        uc.execute().unwrap();

        assert!(!audio.lock().unwrap().is_listening());
        assert!(!stt.lock().unwrap().is_streaming());
        assert_eq!(sink.events(), vec![PipelineEvent::AudioStopped]);
    }

    #[test]
    fn stop_listening_does_not_emit_audio_stopped_when_capture_idle() {
        let audio = Arc::new(Mutex::new(FakeAudioCapture::new_idle()));
        let stt = make_stt_streaming();
        let sink = VecSink::new();

        let uc = StopListeningUseCase::new(audio.clone(), stt.clone(), sink.clone());
        uc.execute().unwrap();

        assert!(sink.events().is_empty());
    }
}
