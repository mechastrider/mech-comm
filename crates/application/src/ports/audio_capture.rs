use mech_comm_domain::{AppResult, AudioCaptureMetrics, AudioChunk, AudioDevice};

pub trait AudioCapture: Send {
    fn start(&mut self, on_audio: Box<dyn FnMut(AudioChunk) + Send + 'static>) -> AppResult<()>;
    fn stop(&mut self) -> AppResult<()>;
    fn set_device(&mut self, device: Option<u32>) -> AppResult<()>;
    fn list_devices(&self) -> AppResult<Vec<AudioDevice>>;
    fn is_listening(&self) -> bool;
    fn metrics(&self) -> AudioCaptureMetrics;

    /// Label for the configured or default input (for diagnostics / event log).
    fn active_input_label(&self) -> String {
        "(unknown input)".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockAudioCapture {
        listening: bool,
    }

    impl MockAudioCapture {
        fn new() -> Self {
            Self { listening: false }
        }
    }

    impl AudioCapture for MockAudioCapture {
        fn start(
            &mut self,
            _on_audio: Box<dyn FnMut(AudioChunk) + Send + 'static>,
        ) -> AppResult<()> {
            self.listening = true;
            Ok(())
        }

        fn stop(&mut self) -> AppResult<()> {
            self.listening = false;
            Ok(())
        }

        fn set_device(&mut self, _device: Option<u32>) -> AppResult<()> {
            Ok(())
        }

        fn list_devices(&self) -> AppResult<Vec<AudioDevice>> {
            Ok(vec![])
        }

        fn is_listening(&self) -> bool {
            self.listening
        }

        fn metrics(&self) -> AudioCaptureMetrics {
            AudioCaptureMetrics::default()
        }
    }

    fn assert_send<T: Send>() {}

    #[test]
    fn mock_implements_trait() {
        let mut mock = MockAudioCapture::new();
        assert!(!mock.is_listening());
        mock.start(Box::new(|_| {})).unwrap();
        assert!(mock.is_listening());
        mock.stop().unwrap();
        assert!(!mock.is_listening());
    }

    #[test]
    fn trait_is_send() {
        assert_send::<MockAudioCapture>();
    }
}
