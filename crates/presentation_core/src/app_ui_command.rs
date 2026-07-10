use mech_comm_application::dto::{
    AppConfig, ConfigSaveState, Language, PipelineEvent, SidePanelState,
};

use crate::app_view_state::{AppViewState, EventFilter, PipelineStatus, StageStatus};
use crate::recoverable_error::RecoverableError;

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
    /// Close the wizard for this session only; does not mark first-run completed.
    DismissFirstRun,
    /// Skip setup: close wizard and mark first-run completed without applying the draft.
    SkipFirstRun {
        now_secs: f64,
    },
    /// Sync the in-wizard draft into view state (e.g. after model path changes).
    UpdateFirstRunDraft {
        draft: AppConfig,
    },
    ApplyRiskySettings {
        draft: AppConfig,
    },
    /// Switch the app language: applies via the risky pipeline (STT swap),
    /// then reloads the active profile variant and reformats the log.
    ChangeLanguage {
        language: Language,
    },
    /// Discard risky draft and close advanced settings modal.
    CancelAdvancedSettings,
    ProfileChanged {
        name: String,
        now_secs: f64,
        log_switch: bool,
    },
    ReloadSelectedProfile {
        now_secs: f64,
    },
    DeviceChanged {
        device_id: String,
        now_secs: f64,
    },
    PersistEventLogFilter {
        filter: EventFilter,
        now_secs: f64,
    },
    ReportSttIssue {
        event_id: u64,
    },
    PersistSidePanelState {
        state: SidePanelState,
        now_secs: f64,
    },
    DismissLastError,
}

pub fn set_last_error(state: &mut AppViewState, message: String) {
    state.last_error = Some(message);
}

pub fn clear_last_error(state: &mut AppViewState) {
    state.last_error = None;
}

pub fn report_recoverable_error(state: &mut AppViewState, error: RecoverableError) {
    let lang = state.settings_draft.ui_language();
    set_last_error(state, error.user_message(lang));
}

pub fn apply_start_running(state: &mut AppViewState) {
    state.status = PipelineStatus::Running;
}

pub fn apply_start_error(state: &mut AppViewState, message: String) {
    state.status = PipelineStatus::Error(message.clone());
    report_recoverable_error(state, RecoverableError::StartPipeline(message));
}

pub fn apply_dismiss_last_error(state: &mut AppViewState) {
    clear_last_error(state);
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

pub fn apply_dismiss_first_run(state: &mut AppViewState) {
    state.first_run_wizard_open = false;
    state.first_run_draft = None;
}

pub fn apply_update_first_run_draft(state: &mut AppViewState, draft: AppConfig) {
    state.settings_draft = draft.clone();
    if state.first_run_wizard_open {
        state.first_run_draft = Some(draft);
    }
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
    clear_last_error(state);
}

pub fn apply_apply_job_failure(state: &mut AppViewState, message: String) {
    state.config_save_state = ConfigSaveState::Failed(message.clone());
    report_recoverable_error(state, RecoverableError::ApplySettings(message));
}

pub fn apply_event_log_filter(state: &mut AppViewState, filter: EventFilter) {
    state.event_filter = filter;
}

/// Updates pipeline stage indicators and metrics from a single [`PipelineEvent`].
pub fn apply_event_to_stages(state: &mut AppViewState, event: &PipelineEvent) {
    match event {
        PipelineEvent::AudioStarted { .. } => {
            state.stages.mic = StageStatus::Ok;
        }
        PipelineEvent::AudioStopped => {
            state.stages.reset_all();
        }
        PipelineEvent::SpeechStart { .. } => {
            state.stages.vad = StageStatus::Ok;
        }
        PipelineEvent::SpeechEnd { .. } => {
            state.stages.vad = StageStatus::Idle;
        }
        PipelineEvent::PartialText { .. } => {
            state.stages.stt = StageStatus::Ok;
        }
        PipelineEvent::FinalText { latency_ms, .. } => {
            state.stages.stt = StageStatus::Ok;
            state.metrics.push_latency(*latency_ms);
        }
        PipelineEvent::CommandRecognized { .. } | PipelineEvent::CommandBlocked { .. } => {
            state.stages.input = StageStatus::Ok;
        }
        PipelineEvent::CommandExecuted { .. } => {
            state.stages.input = StageStatus::Ok;
            state.metrics.command_count += 1;
        }
        PipelineEvent::Error { source, context } => {
            state.metrics.error_count += 1;
            let msg = context.clone();
            match source.as_str() {
                "audio" => state.stages.mic = StageStatus::Error(msg),
                "vad" => state.stages.vad = StageStatus::Error(msg),
                "stt" => state.stages.stt = StageStatus::Error(msg),
                "keyboard" => state.stages.input = StageStatus::Error(msg),
                _ => {}
            }
        }
        PipelineEvent::ProfileChanged { .. } => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mech_comm_application::dto::EventLogFilter;

    #[test]
    fn apply_stop_resets_pipeline_and_stages() {
        let mut state = AppViewState {
            status: PipelineStatus::Running,
            stages: crate::app_view_state::StageStates {
                mic: crate::app_view_state::StageStatus::Ok,
                ..crate::app_view_state::StageStates::default()
            },
            ..AppViewState::default()
        };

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
        let mut state = AppViewState {
            advanced_settings_open: true,
            advanced_settings_draft: Some(AppConfig::default()),
            ..AppViewState::default()
        };

        apply_close_advanced_settings(&mut state);

        assert!(!state.advanced_settings_open);
        assert!(state.advanced_settings_draft.is_none());
    }

    #[test]
    fn sync_discard_draft_updates_open_modal_buffers() {
        let mut state = AppViewState {
            advanced_settings_open: true,
            first_run_wizard_open: true,
            ..AppViewState::default()
        };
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
        assert_eq!(
            state.last_error.as_deref(),
            Some("Не удалось применить настройки: disk full")
        );
    }

    #[test]
    fn clear_last_error_removes_banner_message() {
        let mut state = AppViewState::default();
        set_last_error(&mut state, "oops".into());

        clear_last_error(&mut state);

        assert!(state.last_error.is_none());
    }

    #[test]
    fn apply_start_error_sets_banner_message() {
        let mut state = AppViewState::default();

        apply_start_error(&mut state, "mic unavailable".into());

        assert_eq!(
            state.status,
            PipelineStatus::Error("mic unavailable".into())
        );
        assert_eq!(
            state.last_error.as_deref(),
            Some("Не удалось запустить пайплайн: mic unavailable")
        );
    }

    #[test]
    fn apply_start_running_does_not_clear_unrelated_error() {
        let mut state = AppViewState::default();
        set_last_error(&mut state, "prior profile failure".into());

        apply_start_running(&mut state);

        assert_eq!(state.last_error.as_deref(), Some("prior profile failure"));
        assert_eq!(state.status, PipelineStatus::Running);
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
        assert!(!state.settings_draft.ui.event_log_filter.stt);
    }

    #[test]
    fn apply_begin_first_run_opens_wizard_with_draft() {
        let mut state = AppViewState::default();
        let mut draft = AppConfig::default();
        draft.ui.first_run_completed = false;

        apply_begin_first_run(&mut state, draft.clone());

        assert!(state.first_run_wizard_open);
        assert!(
            !state
                .first_run_draft
                .as_ref()
                .unwrap()
                .ui
                .first_run_completed
        );
    }

    #[test]
    fn apply_dismiss_first_run_closes_without_clearing_completed_flag() {
        let mut state = AppViewState::default();
        let mut draft = AppConfig::default();
        draft.ui.first_run_completed = false;
        apply_begin_first_run(&mut state, draft);

        apply_dismiss_first_run(&mut state);

        assert!(!state.first_run_wizard_open);
        assert!(state.first_run_draft.is_none());
        assert!(!state.settings_draft.ui.first_run_completed);
    }

    #[test]
    fn apply_update_first_run_draft_syncs_open_wizard_buffer() {
        let mut state = AppViewState::default();
        apply_begin_first_run(&mut state, AppConfig::default());
        let mut draft = AppConfig::default();
        draft.stt.sherpa.model_dir = "wizard-path".into();

        apply_update_first_run_draft(&mut state, draft.clone());

        assert_eq!(
            state.first_run_draft.as_ref().unwrap().stt.sherpa.model_dir,
            "wizard-path"
        );
        assert_eq!(state.settings_draft.stt.sherpa.model_dir, "wizard-path");
    }

    #[test]
    fn apply_event_to_stages_per_event_type() {
        let mut s = AppViewState::default();

        apply_event_to_stages(
            &mut s,
            &PipelineEvent::AudioStarted {
                device: "mic".into(),
            },
        );
        assert_eq!(s.stages.mic, StageStatus::Ok);

        apply_event_to_stages(&mut s, &PipelineEvent::SpeechStart { at_ms: 1 });
        assert_eq!(s.stages.vad, StageStatus::Ok);

        apply_event_to_stages(&mut s, &PipelineEvent::SpeechEnd { at_ms: 2 });
        assert_eq!(s.stages.vad, StageStatus::Idle);

        apply_event_to_stages(
            &mut s,
            &PipelineEvent::PartialText {
                text: "fire".into(),
            },
        );
        assert_eq!(s.stages.stt, StageStatus::Ok);

        apply_event_to_stages(
            &mut s,
            &PipelineEvent::FinalText {
                text: "fire".into(),
                latency_ms: 42,
            },
        );
        assert_eq!(s.metrics.avg_latency_ms(), 42.0);

        apply_event_to_stages(
            &mut s,
            &PipelineEvent::CommandRecognized {
                schema_id: "fire".into(),
                confidence: 0.9,
            },
        );
        assert_eq!(s.stages.input, StageStatus::Ok);
        assert_eq!(s.metrics.command_count, 0);

        apply_event_to_stages(
            &mut s,
            &PipelineEvent::CommandBlocked {
                schema_id: "mute".into(),
                confidence: 1.0,
            },
        );
        assert_eq!(s.stages.input, StageStatus::Ok);

        apply_event_to_stages(
            &mut s,
            &PipelineEvent::CommandExecuted {
                schema_id: "fire".into(),
                action: "tap F".into(),
            },
        );
        assert_eq!(s.metrics.command_count, 1);

        let stages_before_profile = s.stages.clone();
        apply_event_to_stages(
            &mut s,
            &PipelineEvent::ProfileChanged {
                profile_id: "mw5".into(),
            },
        );
        assert_eq!(s.stages.mic, stages_before_profile.mic);

        apply_event_to_stages(&mut s, &PipelineEvent::AudioStopped);
        assert_eq!(s.stages.mic, StageStatus::Idle);
        assert_eq!(s.stages.vad, StageStatus::Idle);
    }

    #[test]
    fn apply_event_to_stages_errors_route_to_stage_by_source() {
        for (source, context) in [
            ("audio", "mic fail"),
            ("vad", "vad fail"),
            ("stt", "stt fail"),
            ("keyboard", "keyboard fail"),
        ] {
            let mut s = AppViewState::default();
            apply_event_to_stages(
                &mut s,
                &PipelineEvent::Error {
                    source: source.into(),
                    context: context.into(),
                },
            );
            assert_eq!(s.metrics.error_count, 1);
            match source {
                "audio" => {
                    assert_eq!(s.stages.mic, StageStatus::Error(context.into()));
                }
                "vad" => {
                    assert_eq!(s.stages.vad, StageStatus::Error(context.into()));
                }
                "stt" => {
                    assert_eq!(s.stages.stt, StageStatus::Error(context.into()));
                }
                "keyboard" => {
                    assert_eq!(s.stages.input, StageStatus::Error(context.into()));
                }
                _ => panic!("unexpected source"),
            }
        }

        let mut s = AppViewState::default();
        apply_event_to_stages(
            &mut s,
            &PipelineEvent::Error {
                source: "unknown".into(),
                context: "ignored".into(),
            },
        );
        assert_eq!(s.metrics.error_count, 1);
        assert_eq!(s.stages.mic, StageStatus::Idle);
    }
}
