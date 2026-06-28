#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioChunk {
    pub samples: Vec<i16>,
    pub sample_rate: u32,
    pub channels: u16,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioDevice {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct AudioCaptureMetrics {
    pub captured: u64,
    pub dropped: u64,
    pub last_rms: f32,
    pub queue_depth: usize,
    pub queue_high_water: usize,
    pub queue_capacity: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_chunk_fields() {
        let chunk = AudioChunk {
            samples: vec![0, 100, -100],
            sample_rate: 16000,
            channels: 1,
            timestamp_ms: 12345,
        };
        assert_eq!(chunk.samples.len(), 3);
        assert_eq!(chunk.sample_rate, 16000);
    }

    #[test]
    fn audio_device_fields() {
        let device = AudioDevice {
            id: "device_0".into(),
            name: "Microphone".into(),
            is_default: true,
        };
        assert!(device.is_default);
    }

    #[test]
    fn audio_capture_metrics_default() {
        let metrics = AudioCaptureMetrics::default();
        assert_eq!(metrics.captured, 0);
        assert_eq!(metrics.dropped, 0);
        assert_eq!(metrics.last_rms, 0.0);
        assert_eq!(metrics.queue_depth, 0);
        assert_eq!(metrics.queue_high_water, 0);
        assert_eq!(metrics.queue_capacity, 0);
    }
}
