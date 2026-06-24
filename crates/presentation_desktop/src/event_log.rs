use mech_comm_application::dto::PipelineEvent;

use crate::app_view_state::{EventCategory, EventFilter};

/// One pipeline event with display metadata precomputed at push time (TD-GUI-006).
#[derive(Debug, Clone)]
pub(crate) struct LoggedPipelineEvent {
    pub id: u64,
    pub logged_at_unix_ms: u64,
    pub event: PipelineEvent,
    pub formatted: String,
    pub category: EventCategory,
}

impl LoggedPipelineEvent {
    pub fn new(id: u64, event: PipelineEvent) -> Self {
        let category = EventCategory::from(&event);
        let formatted = format_pipeline_event(&event);
        Self {
            id,
            logged_at_unix_ms: now_ms(),
            event,
            formatted,
            category,
        }
    }
}

pub(crate) fn format_pipeline_event(event: &PipelineEvent) -> String {
    match event {
        PipelineEvent::AudioStarted { device } => {
            format!("[AudioStarted] device={device}")
        }
        PipelineEvent::AudioStopped => "[AudioStopped]".into(),
        PipelineEvent::SpeechStart { at_ms } => {
            format!("[SpeechStart] at={at_ms}ms")
        }
        PipelineEvent::SpeechEnd { at_ms } => {
            format!("[SpeechEnd] at={at_ms}ms")
        }
        PipelineEvent::PartialText { text } => {
            format!("[Partial] {text}")
        }
        PipelineEvent::FinalText { text, latency_ms } => {
            format!("[Final] {text}  ({latency_ms}ms)")
        }
        PipelineEvent::CommandRecognized {
            schema_id,
            confidence,
        } => {
            format!("[Command] {schema_id} (conf={confidence:.2})")
        }
        PipelineEvent::CommandBlocked {
            schema_id,
            confidence,
        } => {
            format!("[Blocked] {schema_id} (conf={confidence:.2}) — channel muted")
        }
        PipelineEvent::CommandExecuted { schema_id, action } => {
            format!("[Executed] {schema_id} \u{2192} {action}")
        }
        PipelineEvent::PresetChanged { preset_id } => {
            format!("[Preset] active={preset_id}")
        }
        PipelineEvent::Error { source, context } => {
            format!("[Error] {source}: {context}")
        }
    }
}

pub(crate) fn filtered_lines_for_copy(
    events: &[LoggedPipelineEvent],
    filter: &EventFilter,
) -> String {
    events
        .iter()
        .filter(|entry| filter.matches_category(entry.category))
        .map(|entry| entry.formatted.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_view_state::AppViewState;

    #[test]
    fn format_pipeline_event_final_text() {
        let event = PipelineEvent::FinalText {
            text: "fire".into(),
            latency_ms: 120,
        };
        assert_eq!(format_pipeline_event(&event), "[Final] fire  (120ms)");
    }

    #[test]
    fn format_pipeline_event_command_and_error_variants() {
        assert_eq!(
            format_pipeline_event(&PipelineEvent::CommandBlocked {
                schema_id: "mute".into(),
                confidence: 0.876,
            }),
            "[Blocked] mute (conf=0.88) — channel muted"
        );
        assert_eq!(
            format_pipeline_event(&PipelineEvent::CommandExecuted {
                schema_id: "fire".into(),
                action: "tap F".into(),
            }),
            "[Executed] fire \u{2192} tap F"
        );
        assert_eq!(
            format_pipeline_event(&PipelineEvent::Error {
                source: "vad".into(),
                context: "timeout".into(),
            }),
            "[Error] vad: timeout"
        );
        assert_eq!(
            format_pipeline_event(&PipelineEvent::PresetChanged {
                preset_id: "mw5".into(),
            }),
            "[Preset] active=mw5"
        );
    }

    #[test]
    fn logged_event_stores_formatted_and_category_at_creation() {
        let event = PipelineEvent::Error {
            source: "stt".into(),
            context: "timeout".into(),
        };
        let logged = LoggedPipelineEvent::new(7, event.clone());
        assert_eq!(logged.id, 7);
        assert_eq!(logged.formatted, format_pipeline_event(&event));
        assert_eq!(logged.category, EventCategory::Error);
    }

    #[test]
    fn filtered_lines_for_copy_respects_filter() {
        let events = vec![
            LoggedPipelineEvent::new(1, PipelineEvent::AudioStopped),
            LoggedPipelineEvent::new(
                2,
                PipelineEvent::FinalText {
                    text: "x".into(),
                    latency_ms: 1,
                },
            ),
        ];
        let filter = EventFilter {
            audio: true,
            speech: false,
            stt: false,
            command: false,
            error: false,
        };
        assert_eq!(filtered_lines_for_copy(&events, &filter), "[AudioStopped]");
    }

    #[test]
    fn filtered_lines_for_copy_after_ring_buffer_rotation() {
        let mut state = AppViewState::default();
        for i in 0..=1000 {
            state.push_event(PipelineEvent::SpeechEnd { at_ms: i as u64 });
        }
        assert_eq!(state.events.len(), 1000);
        state.push_event(PipelineEvent::AudioStopped);

        let text = filtered_lines_for_copy(&state.events, &EventFilter::default());
        assert!(text.ends_with("[AudioStopped]"));
        assert!(!text.contains("[SpeechEnd] at=0ms"));
    }
}
