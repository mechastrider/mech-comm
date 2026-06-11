use egui::Color32;
use mech_comm_application::dto::PipelineEvent;

use crate::app_view_state::EventFilter;
use crate::retro_theme;

/// One pipeline event with its display line precomputed at push time (TD-GUI-006).
#[derive(Debug, Clone)]
pub struct LoggedPipelineEvent {
    pub event: PipelineEvent,
    pub formatted: String,
}

impl LoggedPipelineEvent {
    pub fn new(event: PipelineEvent) -> Self {
        let formatted = format_pipeline_event(&event);
        Self { event, formatted }
    }
}

pub fn format_pipeline_event(event: &PipelineEvent) -> String {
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

pub fn event_display_color(event: &PipelineEvent) -> Option<Color32> {
    match event {
        PipelineEvent::Error { .. } => Some(Color32::from_rgb(255, 120, 120)),
        PipelineEvent::CommandBlocked { .. } => Some(retro_theme::YELLOW_BRIGHT),
        PipelineEvent::CommandRecognized { .. }
        | PipelineEvent::CommandExecuted { .. }
        | PipelineEvent::PresetChanged { .. } => Some(retro_theme::GREEN_BRIGHT),
        PipelineEvent::PartialText { .. } => Some(retro_theme::TEXT_DIM),
        PipelineEvent::FinalText { .. } => Some(retro_theme::AMBER),
        PipelineEvent::AudioStarted { .. }
        | PipelineEvent::AudioStopped
        | PipelineEvent::SpeechStart { .. }
        | PipelineEvent::SpeechEnd { .. } => Some(Color32::from_rgb(0x99, 0x99, 0x99)),
    }
}

/// Filtered lines for copy-to-clipboard; rebuilt only when inputs change.
#[derive(Debug, Clone, Default)]
pub struct FilteredEventLogCache {
    events_len: usize,
    filter: Option<EventFilter>,
    lines: Vec<String>,
}

impl FilteredEventLogCache {
    pub fn lines(&mut self, events: &[LoggedPipelineEvent], filter: &EventFilter) -> &[String] {
        if self.events_len != events.len() || self.filter.as_ref() != Some(filter) {
            self.events_len = events.len();
            self.filter = Some(filter.clone());
            self.lines = events
                .iter()
                .filter(|entry| filter.matches(&entry.event))
                .map(|entry| entry.formatted.clone())
                .collect();
        }
        &self.lines
    }

    pub fn joined(&mut self, events: &[LoggedPipelineEvent], filter: &EventFilter) -> String {
        self.lines(events, filter).join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_view_state::EventCategory;

    #[test]
    fn format_pipeline_event_final_text() {
        let event = PipelineEvent::FinalText {
            text: "fire".into(),
            latency_ms: 120,
        };
        assert_eq!(format_pipeline_event(&event), "[Final] fire  (120ms)");
    }

    #[test]
    fn logged_event_stores_formatted_at_creation() {
        let event = PipelineEvent::Error {
            source: "stt".into(),
            context: "timeout".into(),
        };
        let logged = LoggedPipelineEvent::new(event.clone());
        assert_eq!(logged.formatted, format_pipeline_event(&event));
    }

    #[test]
    fn filtered_cache_rebuilds_on_new_event() {
        let mut cache = FilteredEventLogCache::default();
        let filter = EventFilter::default();
        let mut events = vec![LoggedPipelineEvent::new(PipelineEvent::AudioStopped)];

        assert_eq!(cache.lines(&events, &filter).len(), 1);
        events.push(LoggedPipelineEvent::new(PipelineEvent::SpeechEnd {
            at_ms: 5,
        }));
        assert_eq!(cache.lines(&events, &filter).len(), 2);
    }

    #[test]
    fn filtered_cache_rebuilds_on_filter_change() {
        let mut cache = FilteredEventLogCache::default();
        let mut filter = EventFilter::default();
        let events = vec![
            LoggedPipelineEvent::new(PipelineEvent::AudioStopped),
            LoggedPipelineEvent::new(PipelineEvent::FinalText {
                text: "x".into(),
                latency_ms: 1,
            }),
        ];

        assert_eq!(cache.lines(&events, &filter).len(), 2);

        filter.stt = false;
        let visible = cache.lines(&events, &filter);
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0], "[AudioStopped]");
    }

    #[test]
    fn filtered_cache_keeps_formatted_lines_without_reformatting() {
        let mut cache = FilteredEventLogCache::default();
        let filter = EventFilter::default();
        let events = vec![LoggedPipelineEvent::new(PipelineEvent::PartialText {
            text: "alpha".into(),
        })];
        let first = cache.lines(&events, &filter)[0].clone();
        let second = cache.lines(&events, &filter)[0].clone();
        assert_eq!(first, second);
        assert_eq!(first, "[Partial] alpha");
    }

    #[test]
    fn event_filter_matches_category() {
        let filter = EventFilter {
            audio: true,
            speech: false,
            stt: true,
            command: false,
            error: true,
        };
        assert!(filter.matches(&PipelineEvent::AudioStopped));
        assert!(!filter.matches(&PipelineEvent::SpeechEnd { at_ms: 1 }));
        assert!(filter.matches(&PipelineEvent::FinalText {
            text: "x".into(),
            latency_ms: 0,
        }));
        assert_eq!(
            EventCategory::from(&PipelineEvent::CommandExecuted {
                schema_id: "a".into(),
                action: "b".into(),
            }),
            EventCategory::Command
        );
    }
}
