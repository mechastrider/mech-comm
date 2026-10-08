use serde::{Deserialize, Serialize};

use super::PipelineEvent;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SttJobPhase {
    Submitted,
    Started,
    Finished,
    Failed,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VadFrameState {
    Silence,
    Speech,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VadDecision {
    None,
    SpeechCandidateStarted,
    SpeechCandidateRejected,
    SpeechStart,
    SilenceCandidateStarted,
    SilenceCandidateRejected,
    SpeechEnd,
}

impl VadDecision {
    pub fn is_significant(self) -> bool {
        self != Self::None
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct VadFrameObservation {
    pub frame_timestamp_ms: u64,
    pub probability: f32,
    pub rms: f32,
    pub threshold: f32,
    pub state: VadFrameState,
    pub decision: VadDecision,
    pub speech_run_ms: u32,
    pub silence_run_ms: u32,
    pub decision_duration_ms: Option<u32>,
    pub speech_candidate_peak_probability: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "record_type", rename_all = "snake_case")]
pub enum DiagnosticEvent {
    PipelineEvent {
        event: PipelineEvent,
        channel_seq: u64,
        utterance_id: Option<u64>,
        queue_depth: usize,
        queue_wait_us: Option<u64>,
    },
    EventChannelDrop {
        channel_seq: u64,
        utterance_id: Option<u64>,
        queue_depth: usize,
    },
    AudioWork {
        utterance_id: Option<u64>,
        queue_age_ms: u64,
        audio_duration_ms: u64,
        vad_us: u64,
        stt_us: u64,
        callback_us: u64,
    },
    AudioQueue {
        captured: u64,
        dropped: u64,
        depth: usize,
        high_water: usize,
        capacity: usize,
    },
    VadFrame {
        utterance_id: Option<u64>,
        observation: VadFrameObservation,
    },
    AudioSegment {
        utterance_id: u64,
        prebuffer_ms: u64,
        segment_duration_ms: u64,
        audio_path: Option<String>,
        incomplete: bool,
        outcome: String,
    },
    SttJob {
        utterance_id: Option<u64>,
        phase: SttJobPhase,
        scheduling_us: Option<u64>,
        run_us: Option<u64>,
        audio_ms: Option<u64>,
        outcome: Option<String>,
    },
    SttResult {
        utterance_id: Option<u64>,
        is_final: bool,
        latency_ms: u64,
        text_len: usize,
    },
    CommandAnalysis {
        utterance_id: Option<u64>,
        word_count: usize,
        /// Combined analysis and compound overlap filtering (legacy field name).
        compound_us: u64,
        /// Flat overlap filtering after the combined analysis.
        flat_us: u64,
        total_us: u64,
        matched_count: usize,
        final_to_analysis_ms: Option<u64>,
    },
    KeyboardDispatch {
        utterance_id: Option<u64>,
        schema_id: String,
        action_kind: String,
        final_to_keyboard_ms: Option<u64>,
        call_us: u64,
        success: bool,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vad_frame_serializes_stable_snake_case_decision() {
        let event = DiagnosticEvent::VadFrame {
            utterance_id: Some(7),
            observation: VadFrameObservation {
                frame_timestamp_ms: 123,
                probability: 0.42,
                rms: 0.03,
                threshold: 0.5,
                state: VadFrameState::Silence,
                decision: VadDecision::SpeechCandidateRejected,
                speech_run_ms: 0,
                silence_run_ms: 0,
                decision_duration_ms: Some(64),
                speech_candidate_peak_probability: Some(0.73),
            },
        };

        let value = serde_json::to_value(event).unwrap();
        assert_eq!(value["record_type"], "vad_frame");
        assert_eq!(
            value["observation"]["decision"],
            "speech_candidate_rejected"
        );
        assert_eq!(value["observation"]["decision_duration_ms"], 64);
    }
}
