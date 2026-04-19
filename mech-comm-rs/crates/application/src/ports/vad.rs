use mech_comm_domain::{AudioChunk, VadResult};

pub trait VoiceActivityDetector: Send {
    fn process_chunk(&mut self, chunk: &AudioChunk) -> VadResult;
    fn reset(&mut self);
    fn take_pre_buffer(&mut self) -> Vec<AudioChunk> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mech_comm_domain::AudioChunk;

    struct MockVad;

    impl VoiceActivityDetector for MockVad {
        fn process_chunk(&mut self, _chunk: &AudioChunk) -> VadResult {
            VadResult::Silence
        }

        fn reset(&mut self) {}
    }

    fn assert_send<T: Send>() {}

    #[test]
    fn mock_implements_trait() {
        let mut vad = MockVad;
        let chunk = AudioChunk {
            samples: vec![0],
            sample_rate: 16000,
            channels: 1,
            timestamp_ms: 0,
        };
        assert_eq!(vad.process_chunk(&chunk), VadResult::Silence);
        vad.reset();
    }

    #[test]
    fn trait_is_send() {
        assert_send::<MockVad>();
    }
}
