//! Serializable snapshot for the OBS operator browser dock.

use serde::{Deserialize, Serialize};

use mech_comm_application::dto::{ObsOverlayConfig, ObsOverlayLogMode, PipelineEvent};
use mech_comm_application::dto::{ObsOverlayDensity, ObsOverlayLayout};

use crate::app_view_state::{AppViewState, EventCategory, EventFilter, PipelineStatus};
use crate::snapshot_dto::{LogLineDto, MetricsDto};

/// Appearance settings exposed to the dock frontend and preview iframe.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ObsOverlayConfigDto {
    pub layout: ObsOverlayLayout,
    pub density: ObsOverlayDensity,
    pub log_mode: ObsOverlayLogMode,
    pub max_events: usize,
    pub font_size_px: u16,
}

impl From<&ObsOverlayConfig> for ObsOverlayConfigDto {
    fn from(c: &ObsOverlayConfig) -> Self {
        Self {
            layout: c.layout,
            density: c.density,
            log_mode: c.log_mode,
            max_events: c.max_events,
            font_size_px: c.font_size_px,
        }
    }
}

/// Reduced UI snapshot for the OBS operator dock (no settings modals / profiles).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ObsDockSnapshotDto {
    pub status: crate::app_view_state::PipelineStatus,
    pub stages: crate::app_view_state::StageStates,
    pub metrics: MetricsDto,
    pub events: Vec<LogLineDto>,
    pub event_filter: EventFilter,
    pub dev_enabled: bool,
    pub voice_input_enabled: bool,
    pub relay: Option<DockRelay>,
    pub revision: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DockRelay {
    pub connected: bool,
    pub ready: bool,
    pub muted: bool,
    pub language: String,
}

pub fn event_visible_for_dock(
    log_mode: ObsOverlayLogMode,
    app_filter: &EventFilter,
    event: &PipelineEvent,
) -> bool {
    let category = EventCategory::from(event);
    match log_mode {
        ObsOverlayLogMode::Debug => true,
        ObsOverlayLogMode::MirrorApp => app_filter.matches(event),
        ObsOverlayLogMode::Stream => match category {
            EventCategory::Audio | EventCategory::Speech => false,
            EventCategory::Stt => matches!(event, PipelineEvent::FinalText { .. }),
            EventCategory::Command | EventCategory::Error => true,
        },
    }
}

pub fn build_obs_dock_snapshot(
    view: &AppViewState,
    obs_config: &ObsOverlayConfig,
    voice_input_enabled: bool,
) -> ObsDockSnapshotDto {
    let app_filter = &view.event_filter;
    let max_events = obs_config.max_events.max(1);
    let events: Vec<LogLineDto> = view
        .events
        .iter()
        .filter(|e| !e.private && event_visible_for_dock(obs_config.log_mode, app_filter, &e.event))
        .rev()
        .take(max_events)
        .map(LogLineDto::from)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();

    ObsDockSnapshotDto {
        status: view.status.clone(),
        stages: view.stages.clone(),
        metrics: MetricsDto::from(&view.metrics),
        events,
        event_filter: view.event_filter.clone(),
        dev_enabled: view.settings_draft.dev.enabled,
        voice_input_enabled,
        relay: None,
        revision: view.dock_revision,
    }
}

pub fn touch_dock_revision(state: &mut AppViewState) {
    state.dock_revision = state.dock_revision.wrapping_add(1);
}

pub fn touch_dock_revision_if_running(state: &mut AppViewState) {
    if matches!(state.status, PipelineStatus::Running) {
        touch_dock_revision(state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_view_state::AppViewState;
    use mech_comm_application::dto::{ObsOverlayConfig, PipelineEvent};

    fn push(view: &mut AppViewState, event: PipelineEvent) {
        view.push_event(event);
    }

    #[test]
    fn stream_mode_hides_audio_and_partial() {
        let mut view = AppViewState::default();
        push(
            &mut view,
            PipelineEvent::AudioStarted {
                device: "mic".into(),
            },
        );
        push(
            &mut view,
            PipelineEvent::PartialText {
                text: "ог".into()
            },
        );
        push(
            &mut view,
            PipelineEvent::FinalText {
                text: "огонь".into(),
                latency_ms: 10,
            },
        );
        push(
            &mut view,
            PipelineEvent::CommandExecuted {
                schema_id: "fire".into(),
                action: "tap f".into(),
            },
        );

        let cfg = ObsOverlayConfig {
            log_mode: ObsOverlayLogMode::Stream,
            ..ObsOverlayConfig::default()
        };
        let snap = build_obs_dock_snapshot(&view, &cfg, true);

        assert_eq!(snap.events.len(), 2);
        assert!(snap.events[0].formatted.contains("огонь"));
        assert!(snap.events[1].formatted.contains("Executed"));
    }

    #[test]
    fn mirror_app_respects_event_filter() {
        let mut view = AppViewState::default();
        view.event_filter.audio = false;
        push(
            &mut view,
            PipelineEvent::AudioStarted {
                device: "mic".into(),
            },
        );
        push(
            &mut view,
            PipelineEvent::FinalText {
                text: "test".into(),
                latency_ms: 1,
            },
        );

        let cfg = ObsOverlayConfig::default();
        let snap = build_obs_dock_snapshot(&view, &cfg, true);
        assert_eq!(snap.events.len(), 1);
        assert!(snap.events[0].formatted.contains("test"));
    }

    #[test]
    fn debug_mode_shows_all_categories() {
        let mut view = AppViewState::default();
        view.event_filter.audio = false;
        push(
            &mut view,
            PipelineEvent::AudioStarted {
                device: "mic".into(),
            },
        );

        let cfg = ObsOverlayConfig {
            log_mode: ObsOverlayLogMode::Debug,
            ..ObsOverlayConfig::default()
        };
        let snap = build_obs_dock_snapshot(&view, &cfg, true);
        assert_eq!(snap.events.len(), 1);
    }
}
