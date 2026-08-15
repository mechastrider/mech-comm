use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type")]
pub enum PipelineEvent {
    #[serde(rename = "audio_started")]
    AudioStarted { device: String },
    #[serde(rename = "audio_stopped")]
    AudioStopped,
    #[serde(rename = "speech_start")]
    SpeechStart { at_ms: u64 },
    #[serde(rename = "speech_end")]
    SpeechEnd { at_ms: u64 },
    #[serde(rename = "partial_text")]
    PartialText { text: String },
    #[serde(rename = "final_text")]
    FinalText { text: String, latency_ms: u64 },
    #[serde(rename = "command_recognized")]
    CommandRecognized {
        schema_id: String,
        confidence: f32,
        #[serde(default)]
        source_text: String,
        #[serde(default)]
        word_span: Option<(usize, usize)>,
    },
    #[serde(rename = "command_blocked")]
    CommandBlocked {
        schema_id: String,
        confidence: f32,
        #[serde(default)]
        source_text: String,
        #[serde(default)]
        word_span: Option<(usize, usize)>,
    },
    #[serde(rename = "command_executed")]
    CommandExecuted { schema_id: String, action: String },
    #[serde(rename = "profile_changed")]
    ProfileChanged { profile_id: String },
    #[serde(rename = "error")]
    Error { source: String, context: String },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pipeline_event_roundtrip_json() {
        let events = vec![
            PipelineEvent::AudioStarted {
                device: "mic0".into(),
            },
            PipelineEvent::AudioStopped,
            PipelineEvent::SpeechStart { at_ms: 100 },
            PipelineEvent::SpeechEnd { at_ms: 500 },
            PipelineEvent::PartialText {
                text: "ог".into()
            },
            PipelineEvent::FinalText {
                text: "огонь".into(),
                latency_ms: 120,
            },
            PipelineEvent::CommandRecognized {
                schema_id: "fire".into(),
                confidence: 0.95,
                source_text: "огонь".into(),
                word_span: Some((0, 1)),
            },
            PipelineEvent::CommandBlocked {
                schema_id: "fire".into(),
                confidence: 0.95,
                source_text: "огонь".into(),
                word_span: Some((0, 1)),
            },
            PipelineEvent::CommandExecuted {
                schema_id: "fire".into(),
                action: "KeyPress(f)".into(),
            },
            PipelineEvent::ProfileChanged {
                profile_id: "mw5mercs.default".into(),
            },
            PipelineEvent::Error {
                source: "stt".into(),
                context: "model not found".into(),
            },
        ];

        for original in &events {
            let json = serde_json::to_string(original).unwrap();
            let deserialized: PipelineEvent = serde_json::from_str(&json).unwrap();
            assert_eq!(original, &deserialized);
        }
    }

    #[test]
    fn command_events_default_missing_source_fields() {
        let recognized: PipelineEvent = serde_json::from_str(
            r#"{"type":"command_recognized","schema_id":"fire","confidence":0.9}"#,
        )
        .unwrap();
        let blocked: PipelineEvent = serde_json::from_str(
            r#"{"type":"command_blocked","schema_id":"fire","confidence":0.9}"#,
        )
        .unwrap();
        assert!(matches!(
            recognized,
            PipelineEvent::CommandRecognized {
                source_text,
                word_span: None,
                ..
            } if source_text.is_empty()
        ));
        assert!(matches!(
            blocked,
            PipelineEvent::CommandBlocked {
                source_text,
                word_span: None,
                ..
            } if source_text.is_empty()
        ));
    }
}
