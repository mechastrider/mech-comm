use mech_comm_application::dto::{AppConfig, ConfigSaveState, SidePanelState};

use crate::app_view_state::{AppViewState, EventFilter, PipelineStatus};

/// User-driven UI transitions dispatched through [`crate::controller::UiController::handle`].
#[derive(Debug, Clone, PartialEq)]
pub enum AppUiCommand {
    StartListening,
    StopListening,
    ToggleVoiceInput,
    OpenAdvancedSettings,
    CloseAdvancedSettings,
    BeginFirstRunIfNeeded,
    /// Apply risky draft from first-run wizard, then mark first-run completed.
    CompleteFirstRun {
        draft: AppConfig,
        now_secs: f64,
    },
    /// Skip/close first-run wizard without applying draft; marks first-run completed.
    CloseFirstRun {
        now_secs: f64,
    },
    ApplyRiskySettings {
        draft: AppConfig,
    },
    /// Discard risky draft and close advanced settings modal.
    CancelAdvancedSettings,
    PresetChanged {
        name: String,
        now_secs: f64,
        log_switch: bool,
    },
    ReloadSelectedPreset {
        now_secs: f64,
    },
    DeviceChanged {
        idx: usize,
        now_secs: f64,
    },
    PersistEventLogFilter {
        filter: EventFilter,
        now_secs: f64,
    },
    PersistSidePanelState {
        state: SidePanelState,
        now_secs: f64,
    },
}

pub fn apply_start_running(state: &mut AppViewState) {
    state.status = PipelineStatus::Running;
}

pub fn apply_start_error(state: &mut AppViewState, message: String) {
    state.status = PipelineStatus::Error(message);
}

pub fn apply_stop(state: &mut AppViewState) {
    state.status = PipelineStatus::Idle;
    state.stages.reset_all();
}

pub fn apply_open_advanced_settings(state: &mut AppViewState, draft: AppConfig) {
    let event_filter = EventFilter::from(draft.ui.event_log_filter);
    state.settings_draft = draft.clone();
    state.advanced_settings_draft = Some(draft);
    state.event_filter = event_filter;
    state.advanced_settings_open = true;
}

pub fn apply_close_advanced_settings(state: &mut AppViewState) {
    state.advanced_settings_open = false;
    state.advanced_settings_draft = None;
}

pub fn apply_begin_first_run(state: &mut AppViewState, draft: AppConfig) {
    state.settings_draft = draft.clone();
    state.first_run_draft = Some(draft);
    state.first_run_wizard_open = true;
}

pub fn apply_finish_first_run(state: &mut AppViewState, draft: AppConfig) {
    state.first_run_wizard_open = false;
    state.first_run_draft = None;
    state.settings_draft = draft;
}

pub fn sync_discard_draft_to_view(state: &mut AppViewState, draft: AppConfig) {
    let event_filter = EventFilter::from(draft.ui.event_log_filter);
    state.settings_draft = draft.clone();
    state.event_filter = event_filter;
    if state.advanced_settings_open {
        state.advanced_settings_draft = Some(draft.clone());
    }
    if state.first_run_wizard_open {
        state.first_run_draft = Some(draft);
    }
}

pub fn apply_apply_job_success(state: &mut AppViewState, draft: AppConfig) {
    state.config_save_state = ConfigSaveState::Saved;
    state.event_filter = EventFilter::from(draft.ui.event_log_filter);
    state.settings_draft = draft;
}

pub fn apply_apply_job_failure(state: &mut AppViewState, message: String) {
    state.config_save_state = ConfigSaveState::Failed(message);
}

pub fn apply_event_log_filter(state: &mut AppViewState, filter: EventFilter) {
    state.event_filter = filter;
}

#[cfg(test)]
mod tests {
    use super::*;
    use mech_comm_application::dto::EventLogFilter;

    #[test]
    fn apply_stop_resets_pipeline_and_stages() {
        let mut state = AppViewState::default();
        state.status = PipelineStatus::Running;
        state.stages.mic = crate::app_view_state::StageStatus::Ok;

        apply_stop(&mut state);

        assert_eq!(state.status, PipelineStatus::Idle);
        assert_eq!(state.stages.mic, crate::app_view_state::StageStatus::Idle);
    }

    #[test]
    fn apply_open_advanced_settings_copies_draft_and_filter() {
        let mut state = AppViewState::default();
        let mut draft = AppConfig::default();
        draft.stt.model_path = "modal-model".into();
        draft.ui.event_log_filter = EventLogFilter {
            audio: false,
            ..EventLogFilter::default()
        };

        apply_open_advanced_settings(&mut state, draft.clone());

        assert!(state.advanced_settings_open);
        assert_eq!(
            state
                .advanced_settings_draft
                .as_ref()
                .unwrap()
                .stt
                .model_path,
            "modal-model"
        );
        assert!(!state.event_filter.audio);
        assert_eq!(state.settings_draft.stt.model_path, "modal-model");
    }

    #[test]
    fn apply_close_advanced_settings_clears_modal_draft() {
        let mut state = AppViewState::default();
        state.advanced_settings_open = true;
        state.advanced_settings_draft = Some(AppConfig::default());

        apply_close_advanced_settings(&mut state);

        assert!(!state.advanced_settings_open);
        assert!(state.advanced_settings_draft.is_none());
    }

    #[test]
    fn sync_discard_draft_updates_open_modal_buffers() {
        let mut state = AppViewState::default();
        state.advanced_settings_open = true;
        state.first_run_wizard_open = true;
        let mut draft = AppConfig::default();
        draft.stt.model_path = "discarded".into();

        sync_discard_draft_to_view(&mut state, draft.clone());

        assert_eq!(state.settings_draft.stt.model_path, "discarded");
        assert_eq!(
            state
                .advanced_settings_draft
                .as_ref()
                .unwrap()
                .stt
                .model_path,
            "discarded"
        );
        assert_eq!(
            state.first_run_draft.as_ref().unwrap().stt.model_path,
            "discarded"
        );
    }

    #[test]
    fn apply_apply_job_failure_sets_failed_state() {
        let mut state = AppViewState::default();

        apply_apply_job_failure(&mut state, "disk full".into());

        assert_eq!(
            state.config_save_state,
            ConfigSaveState::Failed("disk full".into())
        );
    }

    #[test]
    fn apply_apply_job_success_refreshes_draft_and_filter() {
        let mut state = AppViewState::default();
        let mut draft = AppConfig::default();
        draft.ui.event_log_filter = EventLogFilter {
            stt: false,
            ..EventLogFilter::default()
        };

        apply_apply_job_success(&mut state, draft.clone());

        assert_eq!(state.config_save_state, ConfigSaveState::Saved);
        assert!(!state.event_filter.stt);
        assert_eq!(state.settings_draft.ui.event_log_filter.stt, false);
    }

    #[test]
    fn apply_begin_first_run_opens_wizard_with_draft() {
        let mut state = AppViewState::default();
        let mut draft = AppConfig::default();
        draft.ui.first_run_completed = false;

        apply_begin_first_run(&mut state, draft.clone());

        assert!(state.first_run_wizard_open);
        assert_eq!(
            state
                .first_run_draft
                .as_ref()
                .unwrap()
                .ui
                .first_run_completed,
            false
        );
    }
}
