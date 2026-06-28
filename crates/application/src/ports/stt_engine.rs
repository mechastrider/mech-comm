use mech_comm_domain::{AppResult, AudioChunk, RecognitionResult};

pub trait SttEngine: Send {
    fn start_streaming(
        &mut self,
        on_result: Box<dyn FnMut(RecognitionResult) + Send + 'static>,
    ) -> AppResult<()>;
    fn set_command_grammar_phrases(&mut self, _phrases: Vec<String>) -> AppResult<()> {
        Ok(())
    }
    fn process_audio(&mut self, chunk: AudioChunk) -> AppResult<()>;
    fn on_utterance_start(&mut self, _prebuffer_chunks: usize) -> AppResult<()> {
        Ok(())
    }
    fn on_utterance_start_traced(
        &mut self,
        utterance_id: u64,
        prebuffer_chunks: usize,
    ) -> AppResult<()> {
        let _ = utterance_id;
        self.on_utterance_start(prebuffer_chunks)
    }
    fn finalize_utterance(&mut self) -> AppResult<()>;
    fn stop_streaming(&mut self) -> AppResult<()>;
    fn is_streaming(&self) -> bool;
}

#[cfg(test)]
mod tests {
    use super::*;
    use mech_comm_domain::AudioChunk;

    struct MockSttEngine {
        streaming: bool,
    }

    impl MockSttEngine {
        fn new() -> Self {
            Self { streaming: false }
        }
    }

    impl SttEngine for MockSttEngine {
        fn start_streaming(
            &mut self,
            _on_result: Box<dyn FnMut(RecognitionResult) + Send + 'static>,
        ) -> AppResult<()> {
            self.streaming = true;
            Ok(())
        }

        fn process_audio(&mut self, _chunk: AudioChunk) -> AppResult<()> {
            Ok(())
        }

        fn finalize_utterance(&mut self) -> AppResult<()> {
            Ok(())
        }

        fn stop_streaming(&mut self) -> AppResult<()> {
            self.streaming = false;
            Ok(())
        }

        fn is_streaming(&self) -> bool {
            self.streaming
        }
    }

    fn assert_send<T: Send>() {}

    #[test]
    fn mock_implements_trait() {
        let mut engine = MockSttEngine::new();
        assert!(!engine.is_streaming());
        engine.start_streaming(Box::new(|_| {})).unwrap();
        assert!(engine.is_streaming());
        let chunk = AudioChunk {
            samples: vec![0],
            sample_rate: 16000,
            channels: 1,
            timestamp_ms: 0,
        };
        engine.process_audio(chunk).unwrap();
        engine.finalize_utterance().unwrap();
        engine.stop_streaming().unwrap();
        assert!(!engine.is_streaming());
    }

    #[test]
    fn trait_is_send() {
        assert_send::<MockSttEngine>();
    }
}
