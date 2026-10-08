use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::Ordering;

use mech_comm_application::dto::PipelineEvent;
use serde::{Deserialize, Serialize};

use crate::app_view_state::PipelineStatus;
use crate::controller::UiController;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProfileLoadPhase {
    #[default]
    Idle,
    Loading,
    Preparing,
    Ready,
    Error,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProfileLoadState {
    pub generation: u64,
    pub phase: ProfileLoadPhase,
    pub profile_id: Option<String>,
    pub title: Option<String>,
    pub error: Option<String>,
}

impl ProfileLoadState {
    pub fn is_loading(&self) -> bool {
        matches!(
            self.phase,
            ProfileLoadPhase::Loading | ProfileLoadPhase::Preparing
        )
    }
}

pub(crate) struct ReadyProfile {
    name: String,
    title: Option<String>,
}

impl UiController {
    pub(crate) fn change_profile(&self, name: &str, now_secs: f64, log_switch: bool) {
        let _submission = self
            .apply_submission
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if self.read_view().profile_load.is_loading()
            || self.read_view().pending_language_reload
            || self.deps.apply_job.is_running()
        {
            return;
        }
        let (previous, was_running) = {
            let view = self.read_view();
            (
                view.selected_profile.clone(),
                view.status == PipelineStatus::Running,
            )
        };
        if was_running {
            self.profile_resume.store(true, Ordering::SeqCst);
        }
        self.deps.execute_uc.pause_for_profile();
        self.deps.start_uc.invalidate_session();
        {
            let mut view = self.write_view();
            view.profile_load = ProfileLoadState {
                generation: view.profile_load.generation + 1,
                phase: ProfileLoadPhase::Loading,
                profile_id: Some(name.to_owned()),
                title: None,
                error: None,
            };
        }
        let name = name.to_owned();
        let loader = self.deps.load_profile_uc.clone();
        let executor = self.deps.execute_uc.clone();
        let stop = self.deps.stop_uc.clone();
        let settings = self.deps.settings.clone();
        let view = self.deps.view_state.clone();
        let events = self.deps.event_sink.clone();
        let had_previous = previous.is_some();
        let spawned = self.profile_job.try_spawn(move || {
            catch_unwind(AssertUnwindSafe(|| {
                stop.execute().map_err(|e| e.to_string())?;
                let prepared = loader.prepare(&name).map_err(|e| e.to_string())?;
                {
                    let mut state = view.write().unwrap_or_else(|e| e.into_inner());
                    state.profile_load.phase = ProfileLoadPhase::Preparing;
                    state.profile_load.title = prepared.snapshot.title.clone();
                }
                let index = executor
                    .prepare_profile(&prepared.snapshot.command_nodes)
                    .map_err(|e| e.to_string())?;
                let snapshot = ReadyProfile {
                    name: prepared.snapshot.name.clone(),
                    title: prepared.snapshot.title.clone(),
                };
                executor
                    .commit_profile(|| {
                        let mut config = settings.active_snapshot()?;
                        let old_profile = config.active_profile_id.clone();
                        config.active_profile_id = Some(name.clone());
                        settings.apply_safe_from(&config, now_secs)?;
                        if let Err(error) = loader.commit(prepared) {
                            config.active_profile_id = old_profile;
                            let _ = settings.apply_safe_from(&config, now_secs);
                            return Err(error);
                        }
                        index.activate();
                        Ok(())
                    })
                    .map_err(|e| e.to_string())?;
                if log_switch && previous.as_deref() != Some(&name) {
                    events.emit(PipelineEvent::ProfileChanged { profile_id: name });
                }
                Ok(snapshot)
            }))
            .unwrap_or_else(|_| Err("profile preparation worker panicked".into()))
        });
        if !spawned {
            self.write_view().profile_load.phase = ProfileLoadPhase::Error;
            self.write_view().profile_load.error = Some("profile worker unavailable".into());
            self.deps.execute_uc.finish_profile_load(had_previous);
        }
    }

    pub fn poll_profile_job(&self) {
        let _submission = self
            .apply_submission
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let Some(result) = self.profile_job.poll_done() else {
            return;
        };
        let ready = {
            let mut view = self.write_view();
            match result {
                Ok(profile) => {
                    view.selected_profile = Some(profile.name);
                    view.profile_load.title = profile.title;
                    view.profile_load.phase = ProfileLoadPhase::Ready;
                    view.profile_load.error = None;
                }
                Err(error) => {
                    view.profile_load.phase = ProfileLoadPhase::Error;
                    view.profile_load.error = Some(error);
                }
            }
            view.selected_profile.is_some()
        };
        self.deps.execute_uc.finish_profile_load(ready);
        if self.profile_resume.swap(false, Ordering::SeqCst) && ready {
            self.start_listening();
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::app_ui_command::AppUiCommand;
    use crate::app_view_state::AppViewState;
    use crate::controller_test_support::test_controller_with_analyzer;
    use mech_comm_application::ports::{command_analyzer::PreparedCommandIndex, CommandAnalyzer};
    use mech_comm_domain::{AppResult, CommandNode, RecognizedCommand};
    use std::sync::{mpsc, Arc, Mutex, RwLock};
    use std::time::{Duration, Instant};

    struct DelayedAnalyzer {
        started: mpsc::Sender<()>,
        release: Mutex<mpsc::Receiver<bool>>,
    }
    impl CommandAnalyzer for DelayedAnalyzer {
        fn analyze(&self, _: &[String]) -> Vec<RecognizedCommand> {
            vec![]
        }
        fn prepare_profile(&self, _: &[CommandNode]) -> AppResult<Box<dyn PreparedCommandIndex>> {
            self.started.send(()).unwrap();
            if self
                .release
                .lock()
                .unwrap()
                .recv_timeout(Duration::from_secs(5))
                .unwrap()
            {
                Ok(Box::new(()))
            } else {
                Err(mech_comm_domain::AppError::Other {
                    message: "test preparation failure".into(),
                })
            }
        }
    }

    pub(crate) fn wait_for_profile(controller: &UiController) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while controller.snapshot_dto().profile_load.is_loading() {
            controller.poll_profile_job();
            assert!(Instant::now() < deadline, "profile job did not complete");
            std::thread::yield_now();
        }
    }

    #[test]
    fn slow_preparation_is_observable_and_duplicate_load_is_rejected() {
        let (started, started_rx) = mpsc::channel();
        let (release, release_rx) = mpsc::channel();
        let view = Arc::new(RwLock::new(AppViewState::default()));
        let controller = test_controller_with_analyzer(
            view,
            Arc::new(DelayedAnalyzer {
                started,
                release: Mutex::new(release_rx),
            }),
        );
        controller.change_profile("new", 0.0, false);
        started_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        let snapshot = controller.snapshot_dto();
        assert_eq!(snapshot.profile_load.phase, ProfileLoadPhase::Preparing);
        assert_eq!(snapshot.selected_profile, None);
        controller.change_profile("duplicate", 0.0, false);
        assert_eq!(
            controller.snapshot_dto().profile_load.profile_id.as_deref(),
            Some("new")
        );
        assert!(controller.apply_risky_settings(Default::default()).is_err());
        controller.handle(AppUiCommand::StartListening);
        assert_eq!(controller.snapshot_dto().status, PipelineStatus::Idle);
        release.send(true).unwrap();
        wait_for_profile(&controller);
        assert_eq!(
            controller.snapshot_dto().selected_profile.as_deref(),
            Some("new")
        );
        assert_eq!(
            controller.snapshot_dto().profile_load.phase,
            ProfileLoadPhase::Ready
        );
    }

    #[test]
    fn failure_retains_previous_selection_and_stop_cancels_auto_resume() {
        let (started, started_rx) = mpsc::channel();
        let (release, release_rx) = mpsc::channel();
        let view = Arc::new(RwLock::new(AppViewState::default()));
        let controller = test_controller_with_analyzer(
            view.clone(),
            Arc::new(DelayedAnalyzer {
                started,
                release: Mutex::new(release_rx),
            }),
        );
        controller.change_profile("old", 0.0, false);
        started_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        release.send(true).unwrap();
        wait_for_profile(&controller);
        controller.handle(AppUiCommand::StartListening);
        assert_eq!(controller.snapshot_dto().status, PipelineStatus::Running);
        controller.change_profile("bad", 0.0, false);
        started_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(controller.snapshot_dto().profile_resume_pending);
        controller.handle(AppUiCommand::StopListening);
        controller.handle(AppUiCommand::ToggleVoiceInput);
        release.send(false).unwrap();
        wait_for_profile(&controller);
        let snapshot = controller.snapshot_dto();
        assert_eq!(snapshot.profile_load.phase, ProfileLoadPhase::Error);
        assert_eq!(snapshot.selected_profile.as_deref(), Some("old"));
        assert_eq!(snapshot.status, PipelineStatus::Idle);
        assert!(!snapshot.voice_input_enabled);
        assert_eq!(
            controller
                .settings()
                .active_snapshot()
                .unwrap()
                .active_profile_id
                .as_deref(),
            Some("old")
        );
        controller.change_profile("retry", 0.0, false);
        started_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        release.send(true).unwrap();
        wait_for_profile(&controller);
        assert_eq!(
            controller.snapshot_dto().profile_load.phase,
            ProfileLoadPhase::Ready
        );
        assert!(!controller.snapshot_dto().voice_input_enabled);
        controller.handle(AppUiCommand::StartListening);
        controller.change_profile("next", 0.0, false);
        started_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        release.send(true).unwrap();
        wait_for_profile(&controller);
        assert_eq!(controller.snapshot_dto().status, PipelineStatus::Running);
        assert!(!controller.snapshot_dto().voice_input_enabled);
        assert!(!controller.snapshot_dto().profile_resume_pending);
    }
    #[test]
    fn language_apply_prepares_the_selected_profile_before_resuming() {
        use mech_comm_application::dto::Language;
        let controller = crate::controller_test_support::test_controller(Arc::new(RwLock::new(
            AppViewState::default(),
        )));
        controller.change_profile("old", 0.0, false);
        wait_for_profile(&controller);
        controller.handle(AppUiCommand::StartListening);
        let mut draft = controller.settings().active_snapshot().unwrap();
        let language = if draft.command_language() == Language::Ru {
            Language::En
        } else {
            Language::Ru
        };
        draft.language = language;
        draft.stt.language = language.code().into();
        draft.stt.sherpa.language = language.code().into();
        let generation = controller.snapshot_dto().profile_load.generation;
        controller.apply_risky_settings(draft).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while controller.snapshot_dto().profile_load.generation == generation {
            controller.poll_apply_job();
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        }
        wait_for_profile(&controller);
        assert_eq!(
            controller.snapshot_dto().profile_load.phase,
            ProfileLoadPhase::Ready
        );
        assert_eq!(
            controller.snapshot_dto().selected_profile.as_deref(),
            Some("old")
        );
        assert_eq!(controller.snapshot_dto().status, PipelineStatus::Running);
    }
}
