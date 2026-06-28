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
        compound_us: u64,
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
