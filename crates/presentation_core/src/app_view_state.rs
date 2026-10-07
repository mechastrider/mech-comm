use std::collections::VecDeque;
use std::sync::RwLock;

use serde::{Deserialize, Serialize};

use mech_comm_application::dto::{
    AppConfig, ConfigSaveState, DevConfig, EventLogFilter, ModelReadinessStatus, PipelineEvent,
};
use mech_comm_domain::AudioDevice;

use crate::event_log::LoggedPipelineEvent;
use crate::obs_dock_snapshot::touch_dock_revision;

const MAX_EVENTS: usize = 1000;
const LATENCY_WINDOW: usize = 32;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum PipelineStatus {
    Idle,
    Running,
    Error(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum StageStatus {
    Idle,
    Ok,
    Error(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StageStates {
    pub mic: StageStatus,
    pub vad: StageStatus,
    pub stt: StageStatus,
    pub input: StageStatus,
}

impl Default for StageStates {
    fn default() -> Self {
        Self {
            mic: StageStatus::Idle,
            vad: StageStatus::Idle,
            stt: StageStatus::Idle,
            input: StageStatus::Idle,
        }
    }
}

impl StageStates {
    pub fn reset_all(&mut self) {
        *self = Self::default();
    }
}

#[derive(Debug, Clone)]
pub struct PipelineMetrics {
    latency_samples: VecDeque<u64>,
    latency_sum: u64,
    pub command_count: u64,
    pub error_count: u64,
    pub dropped_chunks: u64,
    pub audio_level: f32,
}

impl Default for PipelineMetrics {
    fn default() -> Self {
        Self {
            latency_samples: VecDeque::with_capacity(LATENCY_WINDOW),
            latency_sum: 0,
            command_count: 0,
            error_count: 0,
            dropped_chunks: 0,
            audio_level: 0.0,
        }
    }
}

impl PipelineMetrics {
    pub fn push_latency(&mut self, latency_ms: u64) {
        if self.latency_samples.len() >= LATENCY_WINDOW {
            if let Some(old) = self.latency_samples.pop_front() {
                self.latency_sum = self.latency_sum.saturating_sub(old);
            }
        }
        self.latency_samples.push_back(latency_ms);
        self.latency_sum += latency_ms;
    }

    pub fn avg_latency_ms(&self) -> f64 {
        if self.latency_samples.is_empty() {
            0.0
        } else {
            self.latency_sum as f64 / self.latency_samples.len() as f64
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum EventCategory {
    Audio,
    Speech,
    Stt,
    Command,
    Error,
}

impl From<&PipelineEvent> for EventCategory {
    fn from(event: &PipelineEvent) -> Self {
        match event {
            PipelineEvent::AudioStarted { .. } | PipelineEvent::AudioStopped => Self::Audio,
            PipelineEvent::SpeechStart { .. } | PipelineEvent::SpeechEnd { .. } => Self::Speech,
            PipelineEvent::PartialText { .. } | PipelineEvent::FinalText { .. } => Self::Stt,
            PipelineEvent::CommandRecognized { .. }
            | PipelineEvent::CommandBlocked { .. }
            | PipelineEvent::CommandExecuted { .. }
            | PipelineEvent::ProfileChanged { .. } => Self::Command,
            PipelineEvent::Error { .. } => Self::Error,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EventFilter {
    pub audio: bool,
    pub speech: bool,
    pub stt: bool,
    pub command: bool,
    pub error: bool,
}

impl Default for EventFilter {
    fn default() -> Self {
        Self {
            audio: true,
            speech: true,
            stt: true,
            command: true,
            error: true,
        }
    }
}

impl EventFilter {
    pub fn matches(&self, event: &PipelineEvent) -> bool {
        self.matches_category(EventCategory::from(event))
    }

    pub fn matches_category(&self, category: EventCategory) -> bool {
        match category {
            EventCategory::Audio => self.audio,
            EventCategory::Speech => self.speech,
            EventCategory::Stt => self.stt,
            EventCategory::Command => self.command,
            EventCategory::Error => self.error,
        }
    }
}

impl From<EventLogFilter> for EventFilter {
    fn from(p: EventLogFilter) -> Self {
        Self {
            audio: p.audio,
            speech: p.speech,
            stt: p.stt,
            command: p.command,
            error: p.error,
        }
    }
}

impl From<&EventFilter> for EventLogFilter {
    fn from(f: &EventFilter) -> Self {
        Self {
            audio: f.audio,
            speech: f.speech,
            stt: f.stt,
            command: f.command,
            error: f.error,
        }
    }
}

/// Background risky-settings apply: `None` success, `Some(msg)` error.
pub type ApplyJob = crate::background_job::BackgroundJob<Option<String>>;

#[derive(Debug)]
pub struct AppViewState {
    pub status: PipelineStatus,
    pub stages: StageStates,
    pub metrics: PipelineMetrics,
    pub events: Vec<LoggedPipelineEvent>,
    pub(crate) next_event_id: u64,
    pub event_filter: EventFilter,
    /// Input devices from the last refresh.
    pub devices: Vec<AudioDevice>,
    pub selected_device_id: Option<String>,
    pub profiles: Vec<String>,
    pub selected_profile: Option<String>,
    pub profile_load: crate::profile_loading::ProfileLoadState,
    pub advanced_settings_open: bool,
    pub first_run_wizard_open: bool,
    /// Edited only while Advanced Settings modal is open (see TD-GUI-003).
    pub advanced_settings_draft: Option<AppConfig>,
    /// Edited only while first-run wizard is open (see TD-GUI-003).
    pub first_run_draft: Option<AppConfig>,
    pub settings_draft: AppConfig,
    pub config_save_state: ConfigSaveState,
    pub stt_model_status: ModelReadinessStatus,
    pub vad_model_status: ModelReadinessStatus,
    /// Last recoverable user-facing error (dismissible banner).
    pub last_error: Option<String>,
    /// Monotonic counter for OBS dock WebSocket push deduplication.
    pub dock_revision: u64,
    /// Set while a language-switch apply job is in flight: on success the
    /// controller reloads the active profile variant and reformats the log.
    pub pending_language_reload: bool,
    /// In-flight (or last finished) in-app model download.
    pub model_download: Option<crate::model_download::ModelDownloadDto>,
}

impl Default for AppViewState {
    fn default() -> Self {
        Self {
            status: PipelineStatus::Idle,
            stages: StageStates::default(),
            metrics: PipelineMetrics::default(),
            events: Vec::new(),
            next_event_id: 1,
            event_filter: EventFilter::default(),
            devices: Vec::new(),
            selected_device_id: None,
            profiles: Vec::new(),
            selected_profile: None,
            profile_load: Default::default(),
            advanced_settings_open: false,
            first_run_wizard_open: false,
            advanced_settings_draft: None,
            first_run_draft: None,
            settings_draft: AppConfig::default(),
            config_save_state: ConfigSaveState::Idle,
            stt_model_status: ModelReadinessStatus::Unknown,
            vad_model_status: ModelReadinessStatus::Unknown,
            last_error: None,
            dock_revision: 0,
            pending_language_reload: false,
            model_download: None,
        }
    }
}

impl AppViewState {
    pub fn push_event(&mut self, event: PipelineEvent) {
        if let PipelineEvent::PartialText { text } = &event {
            if let Some(prev) = self.events.last() {
                if let PipelineEvent::PartialText { text: prev_text } = &prev.event {
                    if prev_text == text {
                        return;
                    }
                }
            }
        }
        if self.events.len() >= MAX_EVENTS {
            self.events.remove(0);
        }
        let id = self.next_event_id;
        self.next_event_id = self.next_event_id.saturating_add(1);
        let lang = self.settings_draft.ui_language();
        self.events.push(LoggedPipelineEvent::new(id, event, lang));
        touch_dock_revision(self);
    }

    /// Recompute precomputed log lines after a UI language switch;
    /// the OBS dock mirrors `formatted` and follows automatically.
    pub fn reformat_events(&mut self) {
        let lang = self.settings_draft.ui_language();
        for entry in &mut self.events {
            entry.reformat(lang);
        }
        touch_dock_revision(self);
    }
}

pub type SharedViewState = RwLock<AppViewState>;

/// Immutable UI fields captured in a single `read()` per frame (TD-GUI-005).
#[derive(Debug, Clone)]
pub struct UiFrameSnapshot {
    pub status: PipelineStatus,
    pub stages: StageStates,
    pub metrics: PipelineMetrics,
    pub events: Vec<LoggedPipelineEvent>,
    pub event_filter: EventFilter,
    pub dev: DevConfig,
    pub devices: Vec<AudioDevice>,
    pub selected_device_id: Option<String>,
    pub profiles: Vec<String>,
    pub selected_profile: Option<String>,
    pub advanced_settings_open: bool,
    pub first_run_wizard_open: bool,
    pub config_save_state: ConfigSaveState,
    pub last_error: Option<String>,
}

impl UiFrameSnapshot {
    pub fn capture(state: &SharedViewState) -> Self {
        let view = state.read().unwrap();
        Self {
            status: view.status.clone(),
            stages: view.stages.clone(),
            metrics: view.metrics.clone(),
            events: view.events.clone(),
            event_filter: view.event_filter.clone(),
            dev: view.settings_draft.dev.clone(),
            devices: view.devices.clone(),
            selected_device_id: view.selected_device_id.clone(),
            profiles: view.profiles.clone(),
            selected_profile: view.selected_profile.clone(),
            advanced_settings_open: view.advanced_settings_open,
            first_run_wizard_open: view.first_run_wizard_open,
            config_save_state: view.config_save_state.clone(),
            last_error: view.last_error.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_snapshot_captures_devices_and_selected_id() {
        let state = RwLock::new(AppViewState::default());
        {
            let mut view = state.write().unwrap();
            view.devices = vec![AudioDevice {
                id: "mic-a".into(),
                name: "Mic A".into(),
                is_default: true,
            }];
            view.selected_device_id = Some("mic-a".into());
        }

        let snap = UiFrameSnapshot::capture(&state);

        assert_eq!(snap.devices.len(), 1);
        assert_eq!(snap.devices[0].id, "mic-a");
        assert_eq!(snap.selected_device_id.as_deref(), Some("mic-a"));
    }

    #[test]
    fn push_event_skips_consecutive_duplicate_partials() {
        let mut s = AppViewState::default();
        s.push_event(PipelineEvent::PartialText {
            text: "same".into(),
        });
        s.push_event(PipelineEvent::PartialText {
            text: "same".into(),
        });
        assert_eq!(s.events.len(), 1);
    }

    #[test]
    fn push_event_keeps_partial_after_different_partial() {
        let mut s = AppViewState::default();
        s.push_event(PipelineEvent::PartialText { text: "a".into() });
        s.push_event(PipelineEvent::PartialText { text: "ab".into() });
        s.push_event(PipelineEvent::PartialText { text: "ab".into() });
        assert_eq!(s.events.len(), 2);
    }

    #[test]
    fn push_event_preformats_display_line() {
        let mut s = AppViewState::default();
        s.push_event(PipelineEvent::FinalText {
            text: "go".into(),
            latency_ms: 9,
        });
        assert_eq!(s.events[0].formatted, "[Final] go  (9ms)");
    }

    #[test]
    fn push_event_keeps_same_partial_after_non_partial() {
        let mut s = AppViewState::default();
        s.push_event(PipelineEvent::PartialText { text: "x".into() });
        s.push_event(PipelineEvent::SpeechEnd { at_ms: 1 });
        s.push_event(PipelineEvent::PartialText { text: "x".into() });
        assert_eq!(s.events.len(), 3);
    }

    #[test]
    fn event_filter_matches_category_flags() {
        let filter = EventFilter {
            audio: false,
            speech: true,
            stt: false,
            command: true,
            error: false,
        };
        assert!(!filter.matches(&PipelineEvent::AudioStopped));
        assert!(filter.matches(&PipelineEvent::SpeechEnd { at_ms: 0 }));
        assert!(!filter.matches(&PipelineEvent::FinalText {
            text: "x".into(),
            latency_ms: 1,
        }));
        assert!(filter.matches(&PipelineEvent::CommandBlocked {
            schema_id: "mute".into(),
            confidence: 1.0,
            source_text: String::new(),
            word_span: None,
        }));
        assert!(filter.matches(&PipelineEvent::ProfileChanged {
            profile_id: "mw5".into(),
        }));
    }

    #[test]
    fn event_filter_default_matches_all_categories() {
        let filter = EventFilter::default();
        let events = [
            PipelineEvent::AudioStopped,
            PipelineEvent::SpeechEnd { at_ms: 0 },
            PipelineEvent::PartialText { text: "x".into() },
            PipelineEvent::CommandRecognized {
                schema_id: "fire".into(),
                confidence: 1.0,
                source_text: String::new(),
                word_span: None,
            },
            PipelineEvent::Error {
                source: "stt".into(),
                context: "x".into(),
            },
        ];
        for event in events {
            assert!(
                filter.matches(&event),
                "default filter should match {event:?}"
            );
        }
    }
}
