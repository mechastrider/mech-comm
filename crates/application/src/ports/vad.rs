use mech_comm_domain::{AudioChunk, VadResult};

use crate::dto::VadFrameObservation;

pub trait VoiceActivityDetector: Send {
    /// Process one capture chunk. May return multiple transitions when the chunk spans
    /// several internal VAD frames (e.g. 512-sample steps at 16 kHz).
    /// Omit [`VadResult::Silence`] from the vector when there is nothing to report.
    fn process_chunk(&mut self, chunk: &AudioChunk) -> Vec<VadResult>;
    fn set_diagnostics_enabled(&mut self, _enabled: bool) {}
    fn reset(&mut self);
    /// Return the most recent internal frame observation after [`Self::process_chunk`].
    /// The application pipeline normalizes input to one 512-sample VAD frame per call.
    fn take_diagnostic_observation(&mut self) -> Option<VadFrameObservation> {
        None
    }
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
        fn process_chunk(&mut self, _chunk: &AudioChunk) -> Vec<VadResult> {
            Vec::new()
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
        assert!(vad.process_chunk(&chunk).is_empty());
        vad.reset();
    }

    #[test]
    fn trait_is_send() {
        assert_send::<MockVad>();
    }
}
