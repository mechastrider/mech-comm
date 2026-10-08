//! Serializable snapshot of the UI view state for the IPC boundary.
//!
//! The egui frontend reads [`crate::app_view_state::AppViewState`] directly each
//! frame. A webview frontend (Tauri) cannot share Rust types, so it polls a
//! [`UiSnapshotDto`] instead — a flat, `serde`-friendly mirror of everything the
//! UI needs to render one frame.

use serde::{Deserialize, Serialize};

use mech_comm_application::dto::{
    AppConfig, ConfigSaveState, ModelReadinessStatus, PipelineEvent, SettingsApplyStatus,
};

use crate::app_view_state::{
    AppViewState, EventCategory, EventFilter, PipelineMetrics, PipelineStatus, StageStates,
};
use crate::event_log::LoggedPipelineEvent;

/// Upper bound on the number of event-log lines mirrored into a per-poll
/// snapshot. The full ring buffer (`AppViewState::MAX_EVENTS`) is kept in Rust
/// for clipboard export / problem reports; the frontend only needs recent
/// scrollback, so we avoid cloning + serializing the entire log every frame.
pub const MAX_SNAPSHOT_EVENTS: usize = 500;

/// Audio input device, mirrored from `mech_comm_domain::AudioDevice` (which is
/// intentionally `serde`-free to keep the domain layer pure).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AudioDeviceDto {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

/// Flattened metrics; `PipelineMetrics` keeps a private latency window, so the
/// rolling average is exposed via its public accessor.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MetricsDto {
    pub avg_latency_ms: f64,
    pub command_count: u64,
    pub error_count: u64,
    pub dropped_chunks: u64,
    pub audio_level: f32,
}

impl From<&PipelineMetrics> for MetricsDto {
    fn from(m: &PipelineMetrics) -> Self {
        Self {
            avg_latency_ms: m.avg_latency_ms(),
            command_count: m.command_count,
            error_count: m.error_count,
            dropped_chunks: m.dropped_chunks,
            audio_level: m.audio_level,
        }
    }
}

/// One event-log line with its precomputed display string and category.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LogLineDto {
    pub id: u64,
    pub formatted: String,
    pub category: EventCategory,
    pub event: PipelineEvent,
}

impl From<&LoggedPipelineEvent> for LogLineDto {
    fn from(e: &LoggedPipelineEvent) -> Self {
        Self {
            id: e.id,
            formatted: e.formatted.clone(),
            category: e.category,
            event: e.event.clone(),
        }
    }
}

/// Everything the frontend needs to render one frame. Built once per poll under
/// a single read lock by [`crate::controller::UiController::snapshot_dto`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiSnapshotDto {
    pub status: PipelineStatus,
    pub stages: StageStates,
    pub metrics: MetricsDto,
    pub events: Vec<LogLineDto>,
    pub event_filter: EventFilter,
    pub devices: Vec<AudioDeviceDto>,
    pub selected_device_id: Option<String>,
    pub profiles: Vec<String>,
    pub selected_profile: Option<String>,
    pub profile_load: crate::profile_loading::ProfileLoadState,
    pub profile_resume_pending: bool,
    pub advanced_settings_open: bool,
    pub first_run_wizard_open: bool,
    pub settings_draft: AppConfig,
    pub advanced_settings_draft: Option<AppConfig>,
    pub first_run_draft: Option<AppConfig>,
    pub config_save_state: ConfigSaveState,
    pub stt_model_status: ModelReadinessStatus,
    pub vad_model_status: ModelReadinessStatus,
    pub settings_apply_status: SettingsApplyStatus,
    pub last_error: Option<String>,
    /// `settings_draft.dev.enabled`, surfaced so the frontend can gate dev-only UI.
    pub dev_enabled: bool,
    /// Voice command channel armed/muted. Lives outside `AppViewState` (an
    /// `AtomicBool` on the controller), so it is filled in by
    /// [`crate::controller::UiController::snapshot_dto`] after `capture`.
    pub voice_input_enabled: bool,
    /// Whether a risky-settings apply job is running. Like `voice_input_enabled`
    /// this lives on the controller, not `AppViewState`.
    pub apply_running: bool,
    /// In-flight (or last finished) in-app model download.
    pub model_download: Option<crate::model_download::ModelDownloadDto>,
}

impl UiSnapshotDto {
    pub fn capture(view: &AppViewState) -> Self {
        Self {
            status: view.status.clone(),
            stages: view.stages.clone(),
            metrics: MetricsDto::from(&view.metrics),
            events: view
                .events
                .iter()
                .skip(view.events.len().saturating_sub(MAX_SNAPSHOT_EVENTS))
                .map(LogLineDto::from)
                .collect(),
            event_filter: view.event_filter.clone(),
            devices: view
                .devices
                .iter()
                .map(|d| AudioDeviceDto {
                    id: d.id.clone(),
                    name: d.name.clone(),
                    is_default: d.is_default,
                })
                .collect(),
            selected_device_id: view.selected_device_id.clone(),
            profiles: view.profiles.clone(),
            selected_profile: view.selected_profile.clone(),
            profile_load: view.profile_load.clone(),
            profile_resume_pending: false,
            advanced_settings_open: view.advanced_settings_open,
            first_run_wizard_open: view.first_run_wizard_open,
            dev_enabled: view.settings_draft.dev.enabled,
            settings_draft: view.settings_draft.clone(),
            advanced_settings_draft: view.advanced_settings_draft.clone(),
            first_run_draft: view.first_run_draft.clone(),
            config_save_state: view.config_save_state.clone(),
            stt_model_status: view.stt_model_status,
            vad_model_status: view.vad_model_status,
            settings_apply_status: SettingsApplyStatus::default(),
            last_error: view.last_error.clone(),
            // Filled in by `UiController::snapshot_dto`, which holds the atomic
            // and the apply job.
            voice_input_enabled: false,
            apply_running: false,
            model_download: view.model_download.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_view_state::{AppViewState, PipelineStatus};
    use mech_comm_application::dto::PipelineEvent;
    use mech_comm_domain::AudioDevice;

    #[test]
    fn snapshot_reflects_mutated_view_state() {
        let mut view = AppViewState {
            status: PipelineStatus::Running,
            devices: vec![AudioDevice {
                id: "mic-a".into(),
                name: "Mic A".into(),
                is_default: true,
            }],
            selected_device_id: Some("mic-a".into()),
            ..AppViewState::default()
        };
        view.push_event(PipelineEvent::FinalText {
            text: "fire".into(),
            latency_ms: 12,
        });

        let dto = UiSnapshotDto::capture(&view);

        assert_eq!(dto.status, PipelineStatus::Running);
        assert_eq!(dto.devices.len(), 1);
        assert_eq!(dto.devices[0].id, "mic-a");
        assert_eq!(dto.selected_device_id.as_deref(), Some("mic-a"));
        assert_eq!(dto.events.len(), 1);
        assert_eq!(dto.events[0].formatted, "[Final] fire  (12ms)");
    }

    #[test]
    fn snapshot_caps_events_and_keeps_most_recent() {
        let mut view = AppViewState::default();
        let total = MAX_SNAPSHOT_EVENTS + 50;
        for i in 0..total {
            view.push_event(PipelineEvent::FinalText {
                text: format!("cmd-{i}"),
                latency_ms: 1,
            });
        }

        let dto = UiSnapshotDto::capture(&view);

        assert_eq!(dto.events.len(), MAX_SNAPSHOT_EVENTS);
        // The cap keeps the newest events: the last line must be the last pushed.
        assert_eq!(
            dto.events.last().unwrap().formatted,
            format!("[Final] cmd-{}  (1ms)", total - 1)
        );
    }

    #[test]
    fn snapshot_json_round_trips() {
        let mut view = AppViewState::default();
        view.push_event(PipelineEvent::CommandBlocked {
            schema_id: "mute".into(),
            confidence: 0.9,
            source_text: String::new(),
            word_span: None,
        });
        let dto = UiSnapshotDto::capture(&view);

        let json = serde_json::to_string(&dto).expect("serialize snapshot");
        let back: UiSnapshotDto = serde_json::from_str(&json).expect("deserialize snapshot");

        assert_eq!(back.events.len(), 1);
        assert_eq!(back.events[0].event, dto.events[0].event);
        assert_eq!(back.event_filter, dto.event_filter);
    }
}
