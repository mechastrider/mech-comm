use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use mech_comm_application::dto::{
    model_catalog, settings_policy, AppConfig, DiagnosticEvent, Language, ModelReadinessStatus,
    PipelineEvent, SettingsApplyState, SttConfig, SttEngineKind,
};
use mech_comm_application::ports::event_sink::EventSession;
use mech_comm_application::ports::{
    AudioCapture, EventSink, ModelDownloadPhase, ModelDownloader, NoopRuntimeDiagnostics,
    RuntimeDiagnostics,
};
use mech_comm_application::use_cases::{
    ExecuteCommandUseCase, LoadProfileUseCase, SettingsUseCase, StartListeningUseCase,
    StopListeningUseCase,
};

use crate::app_ui_command::{
    apply_apply_job_failure, apply_apply_job_success, apply_begin_first_run,
    apply_close_advanced_settings, apply_dismiss_first_run, apply_dismiss_last_error,
    apply_event_log_filter, apply_event_to_stages, apply_finish_first_run,
    apply_open_advanced_settings, apply_start_error, apply_start_running, apply_stop,
    apply_update_first_run_draft, clear_last_error, report_recoverable_error,
    sync_discard_draft_to_view, AppUiCommand,
};
use crate::app_view_state::{AppViewState, ApplyJob, EventFilter, PipelineStatus, SharedViewState};
use crate::muted_command_cue;
use crate::obs_dock_snapshot::{
    build_obs_dock_snapshot, touch_dock_revision, touch_dock_revision_if_running,
    ObsDockSnapshotDto,
};
use crate::problem_report::write_stt_problem_report;
use crate::recoverable_error::RecoverableError;

const CHANNEL_BOUND: usize = 500;
const MAX_BATCH: usize = 100;

pub struct ChannelEventSink {
    tx: SyncSender<QueuedPipelineEvent>,
    diagnostics: Arc<dyn RuntimeDiagnostics>,
    next_seq: AtomicU64,
    depth: Arc<AtomicUsize>,
}

#[cfg(test)]
mod channel_tests {
    use super::*;

    #[derive(Default)]
    struct VecDiagnostics {
        events: Mutex<Vec<DiagnosticEvent>>,
    }

    impl RuntimeDiagnostics for VecDiagnostics {
        fn try_record(&self, event: DiagnosticEvent) {
            self.events.lock().unwrap().push(event);
        }
    }

    #[test]
    fn channel_preserves_trace_and_reports_overflow() {
        let diagnostics = Arc::new(VecDiagnostics::default());
        let (rx, sink) = ChannelEventSink::create_with_diagnostics(diagnostics.clone());
        sink.emit_traced(PipelineEvent::AudioStopped, Some(17));

        let queued = rx.recv().unwrap();
        assert_eq!(queued.utterance_id, Some(17));
        queued.depth.fetch_sub(1, Ordering::Relaxed);

        for _ in 0..CHANNEL_BOUND {
            sink.emit(PipelineEvent::AudioStopped);
        }
        sink.emit_traced(PipelineEvent::AudioStopped, Some(99));

        assert!(diagnostics.events.lock().unwrap().iter().any(|event| {
            matches!(
                event,
                DiagnosticEvent::EventChannelDrop {
                    utterance_id: Some(99),
                    ..
                }
            )
        }));
    }
}

pub struct QueuedPipelineEvent {
    event: PipelineEvent,
    utterance_id: Option<u64>,
    session: Option<EventSession>,
    channel_seq: u64,
    enqueued_at: Instant,
    depth: Arc<AtomicUsize>,
}

impl ChannelEventSink {
    pub fn create() -> (Receiver<QueuedPipelineEvent>, Arc<Self>) {
        Self::create_with_diagnostics(Arc::new(NoopRuntimeDiagnostics))
    }

    pub fn create_with_diagnostics(
        diagnostics: Arc<dyn RuntimeDiagnostics>,
    ) -> (Receiver<QueuedPipelineEvent>, Arc<Self>) {
        let (tx, rx) = sync_channel(CHANNEL_BOUND);
        (
            rx,
            Arc::new(Self {
                tx,
                diagnostics,
                next_seq: AtomicU64::new(1),
                depth: Arc::new(AtomicUsize::new(0)),
            }),
        )
    }

    fn emit_inner(
        &self,
        event: PipelineEvent,
        utterance_id: Option<u64>,
        session: Option<EventSession>,
    ) {
        let channel_seq = self.next_seq.fetch_add(1, Ordering::Relaxed);
        let depth = self.depth.fetch_add(1, Ordering::Relaxed) + 1;
        let queued = QueuedPipelineEvent {
            event,
            utterance_id,
            session,
            channel_seq,
            enqueued_at: Instant::now(),
            depth: self.depth.clone(),
        };
        if let Err(error) = self.tx.try_send(queued) {
            self.depth.fetch_sub(1, Ordering::Relaxed);
            self.diagnostics
                .try_record(DiagnosticEvent::EventChannelDrop {
                    channel_seq,
                    utterance_id,
                    queue_depth: depth.saturating_sub(1),
                });
            tracing::warn!(%error, "event channel full or closed, dropping event");
        }
    }
}

impl EventSink for ChannelEventSink {
    fn emit_in_session(
        &self,
        event: PipelineEvent,
        utterance_id: Option<u64>,
        session: &EventSession,
    ) {
        self.emit_inner(event, utterance_id, Some(session.clone()));
    }

    fn emit(&self, event: PipelineEvent) {
        self.emit_inner(event, None, None);
    }

    fn emit_traced(&self, event: PipelineEvent, utterance_id: Option<u64>) {
        self.emit_inner(event, utterance_id, None);
    }
}

pub struct UiDependencies {
    pub start_uc: Arc<StartListeningUseCase>,
    pub stop_uc: Arc<StopListeningUseCase>,
    pub execute_uc: Arc<ExecuteCommandUseCase>,
    pub event_sink: Arc<dyn EventSink>,
    pub audio: Arc<Mutex<dyn AudioCapture>>,
    pub load_profile_uc: Arc<LoadProfileUseCase>,
    pub view_state: Arc<SharedViewState>,
    pub voice_input_enabled: Arc<AtomicBool>,
    pub settings: Arc<SettingsUseCase>,
    pub apply_job: ApplyJob,
    /// `None` in fake/demo builds: the wizard hides the download button
    /// and falls back to manual model paths.
    pub model_downloader: Option<Arc<dyn ModelDownloader>>,
}

pub struct UiController {
    pub(crate) deps: UiDependencies,
    download_cancel: Arc<AtomicBool>,
    pub(crate) apply_submission: Mutex<()>,
    pub(crate) profile_job:
        crate::background_job::BackgroundJob<Result<crate::profile_loading::ReadyProfile, String>>,
    pub(crate) profile_resume: Arc<AtomicBool>,
}

impl UiController {
    pub fn new(deps: UiDependencies) -> Self {
        deps.execute_uc.pause_for_profile();
        Self {
            deps,
            download_cancel: Arc::new(AtomicBool::new(false)),
            apply_submission: Mutex::new(()),
            profile_job: crate::background_job::BackgroundJob::new(),
            profile_resume: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn settings(&self) -> &Arc<SettingsUseCase> {
        &self.deps.settings
    }

    pub fn apply_job(&self) -> &ApplyJob {
        &self.deps.apply_job
    }

    pub fn view_state(&self) -> &Arc<SharedViewState> {
        &self.deps.view_state
    }

    /// Read the shared view state, recovering from lock poisoning rather than
    /// panicking. A panic in one UI operation must not cascade into a crash on
    /// every subsequent snapshot/command (mirrors `BackgroundJob`'s tolerance).
    pub(crate) fn read_view(&self) -> std::sync::RwLockReadGuard<'_, AppViewState> {
        self.deps
            .view_state
            .read()
            .unwrap_or_else(|e| e.into_inner())
    }

    /// Write the shared view state, recovering from lock poisoning.
    pub(crate) fn write_view(&self) -> std::sync::RwLockWriteGuard<'_, AppViewState> {
        self.deps
            .view_state
            .write()
            .unwrap_or_else(|e| e.into_inner())
    }

    /// Serializable snapshot of the current view state for the IPC boundary,
    /// built under a single read lock (the webview's per-poll equivalent of the
    /// egui frontend's `UiFrameSnapshot::capture`).
    pub fn snapshot_dto(&self) -> crate::snapshot_dto::UiSnapshotDto {
        let mut dto = {
            let view = self.read_view();
            crate::snapshot_dto::UiSnapshotDto::capture(&view)
        };
        dto.voice_input_enabled = self
            .deps
            .voice_input_enabled
            .load(std::sync::atomic::Ordering::SeqCst);
        dto.apply_running = self.deps.apply_job.is_running();
        dto.profile_resume_pending = self.profile_resume.load(Ordering::SeqCst);
        dto.settings_apply_status = self
            .deps
            .settings
            .apply_status_snapshot()
            .unwrap_or_default();
        dto
    }

    /// Serializable snapshot for the OBS operator browser dock.
    pub fn obs_dock_snapshot(&self) -> ObsDockSnapshotDto {
        let view = self.read_view();
        let obs_config = view.settings_draft.obs_overlay.clone();
        let voice = self
            .deps
            .voice_input_enabled
            .load(std::sync::atomic::Ordering::SeqCst);
        let mut dto = build_obs_dock_snapshot(&view, &obs_config, voice);
        if let Some((true, connected, ready, muted)) = self.dialogue().map(|d| d.operator_state()) {
            dto.relay = Some(crate::obs_dock_snapshot::DockRelay {
                connected,
                ready,
                muted,
                language: view.settings_draft.ui_language().code().into(),
            });
        }
        dto
    }

    fn bump_dock_revision(&self) {
        let mut s = self.write_view();
        touch_dock_revision(&mut s);
    }

    /// Full event-log text for the clipboard, honouring the active category
    /// filter. Reads the complete ring buffer directly (the per-poll snapshot is
    /// capped, so copying must not go through it).
    pub fn event_log_text(&self) -> String {
        let view = self.read_view();
        crate::event_log::filtered_lines_for_copy(&view.events, &view.event_filter)
    }

    /// Read-only command reference built from the last successfully loaded,
    /// system-command-merged profile tree. This stays off the hot UI snapshot path.
    pub fn command_catalog(&self) -> Result<crate::command_catalog::CommandCatalogDto, String> {
        let snapshot = self
            .deps
            .load_profile_uc
            .loaded_profile_snapshot()
            .ok_or_else(|| "no command profile is loaded".to_string())?;
        let lang = self.read_view().settings_draft.ui_language();
        Ok(crate::command_catalog::build_command_catalog(
            &snapshot, lang,
        ))
    }

    pub fn voice_input_enabled(&self) -> &Arc<AtomicBool> {
        &self.deps.voice_input_enabled
    }

    fn report_error(&self, error: RecoverableError) {
        let mut s = self.write_view();
        report_recoverable_error(&mut s, error);
    }

    fn clear_recoverable_error(&self) {
        let mut s = self.write_view();
        clear_last_error(&mut s);
    }

    pub fn handle(&self, command: AppUiCommand) {
        match command {
            AppUiCommand::StartListening => self.start_listening(),
            AppUiCommand::StopListening => self.stop_listening(),
            AppUiCommand::ToggleVoiceInput => self.toggle_voice_input(),
            AppUiCommand::OpenAdvancedSettings => self.open_advanced_settings_modal(),
            AppUiCommand::CloseAdvancedSettings => self.close_advanced_settings_modal(),
            AppUiCommand::BeginFirstRunIfNeeded => self.begin_first_run_if_needed(),
            AppUiCommand::DismissFirstRun => self.dismiss_first_run(),
            AppUiCommand::CompleteOnboardingTour { now_secs } => {
                self.complete_onboarding_tour(now_secs)
            }
            AppUiCommand::UpdateFirstRunDraft { draft } => self.update_first_run_draft(*draft),
            AppUiCommand::ChangeLanguage { language } => self.change_language(language),
            AppUiCommand::CancelAdvancedSettings => {
                self.discard_risky_settings();
                self.close_advanced_settings_modal();
            }
            AppUiCommand::ProfileChanged {
                name,
                now_secs,
                log_switch,
            } => self.change_profile(&name, now_secs, log_switch),
            AppUiCommand::ReloadSelectedProfile { now_secs } => {
                self.reload_selected_profile(now_secs)
            }
            AppUiCommand::DeviceChanged {
                device_id,
                now_secs,
            } => self.change_device(&device_id, now_secs),
            AppUiCommand::PersistEventLogFilter { filter, now_secs } => {
                self.persist_event_log_filter(filter, now_secs)
            }
            AppUiCommand::ReportSttIssue { event_id } => self.report_stt_issue(event_id),
            AppUiCommand::PersistSidePanelState { state, now_secs } => {
                self.persist_side_panel_state(state, now_secs)
            }
            AppUiCommand::DismissLastError => {
                let mut s = self.write_view();
                apply_dismiss_last_error(&mut s);
            }
        }
    }

    pub fn tick_settings_persist(&self, now_secs: f64) {
        if let Err(e) = self.deps.settings.tick_persist(now_secs) {
            tracing::error!(error = %e, "settings persist tick failed");
            self.report_error(RecoverableError::PersistSettings(e.to_string()));
        }
        if let Ok(snap) = self.deps.settings.save_state_snapshot() {
            let mut s = self.write_view();
            s.config_save_state = snap;
        }
    }

    pub fn poll_apply_job(&self) {
        let Some(opt_err) = self.deps.apply_job.poll_done() else {
            return;
        };
        let mut s = self.write_view();
        let language_reload = std::mem::take(&mut s.pending_language_reload);
        match opt_err {
            None => {
                if let Ok(d) = self.deps.settings.draft_snapshot() {
                    apply_apply_job_success(&mut s, d);
                } else {
                    s.config_save_state = mech_comm_application::dto::ConfigSaveState::Saved;
                }
                if language_reload {
                    s.reformat_events();
                    drop(s);
                    self.finish_language_switch();
                }
            }
            Some(msg) => {
                apply_apply_job_failure(&mut s, msg);
                let ready = s.selected_profile.is_some();
                drop(s);
                if language_reload {
                    self.deps.execute_uc.finish_profile_load(ready);
                    if self.profile_resume.swap(false, Ordering::SeqCst) && ready {
                        self.start_listening();
                    }
                }
            }
        }
    }

    /// Post-apply half of a language switch: the neutral profile id now
    /// resolves to the other language variant, so reload it and refresh
    /// the profile list and STT model status.
    fn finish_language_switch(&self) {
        let now = std::time::SystemTime::UNIX_EPOCH
            .elapsed()
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0);
        if self.read_view().selected_profile.is_some() {
            self.reload_selected_profile(now);
        } else {
            self.profile_resume.store(false, Ordering::SeqCst);
        }
        self.refresh_profiles();
        self.refresh_stt_model_status();
    }

    fn change_language(&self, language: Language) {
        let Ok(active) = self.deps.settings.active_snapshot() else {
            return;
        };
        if active.language == language {
            return;
        }
        let mut draft = active;
        draft.language = language;
        draft.stt.language = language.code().to_string();
        draft.stt.sherpa.language = language.code().to_string();
        let spec = model_catalog::suggested_stt_spec(language);
        let (mode, _) = model_catalog::suggested_sherpa_setup(language);
        draft.stt.engine = SttEngineKind::Sherpa;
        draft.stt.sherpa.mode = mode;
        let suggested_path = model_catalog::default_install_path(spec);
        let current = draft.stt.sherpa.model_dir.trim();
        // Only replace empty paths or stock suggested folders — keep custom dirs.
        if current.is_empty() || is_known_suggested_sherpa_dir(current) {
            draft.stt.sherpa.model_dir = suggested_path;
        }
        drop(self.apply_risky_settings(draft));
    }

    pub fn draft_risky_differs_from_active(&self, draft: &AppConfig) -> bool {
        self.deps
            .settings
            .active_snapshot()
            .ok()
            .map(|active| settings_policy::risky_parts_differ(&active, draft))
            .unwrap_or(false)
    }

    pub fn refresh_stt_model_status(&self) {
        let draft = config_for_status_snapshot(&self.read_view());
        self.refresh_model_statuses_for(&draft);
    }

    pub fn refresh_stt_model_status_for(&self, stt: &SttConfig) -> ModelReadinessStatus {
        let engine = stt.engine;
        let path = match stt.engine {
            SttEngineKind::Vosk => stt.model_path.clone(),
            SttEngineKind::Sherpa => stt.sherpa.model_dir.clone(),
        };
        let status = model_status_for_path(&path);
        tracing::debug!(?engine, path = %path, ?status, "STT model status refreshed");
        let mut s = self.write_view();
        s.stt_model_status = status;
        status
    }

    pub fn refresh_model_statuses_for(&self, draft: &AppConfig) {
        let stt_status = stt_model_status(&draft.stt);
        let vad_path = draft.vad.model_path.as_deref().unwrap_or_default();
        let vad_status = model_status_for_path(vad_path);
        tracing::debug!(
            stt_path = %stt_model_path(&draft.stt),
            vad_path,
            ?stt_status,
            ?vad_status,
            "model statuses refreshed"
        );
        let mut s = self.write_view();
        s.stt_model_status = stt_status;
        s.vad_model_status = vad_status;
    }

    pub fn refresh_devices(&self) {
        if let Ok(audio) = self.deps.audio.lock() {
            if let Ok(devs) = audio.list_devices() {
                let mut s = self.write_view();
                s.devices = devs;
            }
        }
    }

    /// After [`Self::refresh_devices`] and [`Self::refresh_profiles`], mirrors persisted
    /// [`mech_comm_application::dto::AppConfig`] into the UI: draft snapshot, microphone
    /// selection + backend `set_device`, active profile buffers, STT path status.
    pub fn sync_view_from_persisted_settings(&self, now_secs: f64) {
        let _ = self.deps.settings.sync_draft_from_active();
        if let Ok(d) = self.deps.settings.draft_snapshot() {
            let event_filter = EventFilter::from(d.ui.event_log_filter);
            let mut s = self.write_view();
            s.settings_draft = d;
            s.event_filter = event_filter;
        }

        if let Ok(cfg) = self.deps.settings.active_snapshot() {
            if let Some(ref saved_id) = cfg.audio.device_id {
                let idx = {
                    let s = self.read_view();
                    s.devices.iter().position(|d| d.id == saved_id.as_str())
                };
                if let Some(idx) = idx {
                    if let Ok(mut audio) = self.deps.audio.lock() {
                        if let Err(e) = audio.set_device(Some(idx as u32)) {
                            tracing::warn!(error = %e, "failed to restore saved audio device");
                        } else {
                            let mut s = self.write_view();
                            s.selected_device_id = Some(saved_id.clone());
                        }
                    }
                } else {
                    tracing::warn!(
                        device_id = %saved_id,
                        "saved audio device_id not found in current device list"
                    );
                }
            }

            if let Some(name) = cfg.active_profile_id.as_deref() {
                self.change_profile(name, now_secs, false);
            }
        }

        self.refresh_stt_model_status();
        if let Ok(snap) = self.deps.settings.save_state_snapshot() {
            let mut s = self.write_view();
            s.config_save_state = snap;
        }
    }

    pub fn refresh_profiles(&self) {
        if let Ok(names) = self.deps.load_profile_uc.list_profiles() {
            let mut s = self.write_view();
            s.profiles = names;
        }
    }

    pub fn refresh_metrics(&self) {
        if let Ok(audio) = self.deps.audio.lock() {
            let m = audio.metrics();
            drop(audio);
            let mut s = self.write_view();
            s.metrics.dropped_chunks = m.dropped;
            s.metrics.audio_level = (m.last_rms * 18.0).clamp(0.0, 1.0);
            touch_dock_revision_if_running(&mut s);
        }
    }

    pub(crate) fn start_listening(&self) {
        if self.read_view().profile_load.is_loading()
            || self.read_view().selected_profile.is_none()
            || self.deps.apply_job.is_running()
        {
            return;
        }
        match self.deps.start_uc.execute() {
            Ok(()) => {
                let mut s = self.write_view();
                apply_start_running(&mut s);
                touch_dock_revision(&mut s);
            }
            Err(e) => {
                tracing::error!(error = %e, "failed to start pipeline");
                let mut s = self.write_view();
                apply_start_error(&mut s, e.to_string());
                touch_dock_revision(&mut s);
            }
        }
    }

    pub fn dialogue(&self) -> Option<&mech_comm_application::dialogue::Dialogue> {
        self.deps.execute_uc.dialogue.as_ref()
    }
    fn stop_listening(&self) {
        self.deps.execute_uc.cancel_dialogue();
        self.profile_resume.store(false, Ordering::SeqCst);
        self.deps.start_uc.invalidate_session();
        if self.read_view().profile_load.is_loading() {
            apply_stop(&mut self.write_view());
            return;
        }
        if let Err(e) = self.deps.stop_uc.execute() {
            tracing::error!(error = %e, "failed to stop pipeline");
        }
        let mut s = self.write_view();
        apply_stop(&mut s);
        touch_dock_revision(&mut s);
    }

    fn toggle_voice_input(&self) {
        let was_enabled = self
            .deps
            .voice_input_enabled
            .fetch_xor(true, std::sync::atomic::Ordering::SeqCst);
        self.deps.execute_uc.cancel_dialogue();
        tracing::info!(enabled = !was_enabled, "voice command channel toggled");
        self.bump_dock_revision();
    }

    fn open_advanced_settings_modal(&self) {
        let _ = self.deps.settings.sync_draft_from_active();
        if let Ok(d) = self.deps.settings.draft_snapshot() {
            let mut s = self.write_view();
            apply_open_advanced_settings(&mut s, d);
        }
    }

    fn close_advanced_settings_modal(&self) {
        let mut s = self.write_view();
        apply_close_advanced_settings(&mut s);
    }

    fn begin_first_run_if_needed(&self) {
        let need = self
            .deps
            .settings
            .active_snapshot()
            .map(|c| !c.ui.first_run_completed)
            .unwrap_or(true);
        if !need {
            return;
        }
        let _ = self.deps.settings.sync_draft_from_active();
        if let Ok(d) = self.deps.settings.draft_snapshot() {
            self.deps.execute_uc.set_preview_only(true);
            let mut s = self.write_view();
            apply_begin_first_run(&mut s, d);
        }
    }

    fn dismiss_first_run(&self) {
        if !self.read_view().first_run_wizard_open {
            return;
        }
        self.end_wizard_listening();
        let mut s = self.write_view();
        apply_dismiss_first_run(&mut s);
    }

    fn end_wizard_listening(&self) {
        self.stop_listening();
        self.deps.execute_uc.set_preview_only(false);
    }

    fn complete_onboarding_tour(&self, now_secs: f64) {
        let Ok(mut cfg) = self.deps.settings.active_snapshot() else {
            return;
        };
        cfg.ui.onboarding_tour_completed = true;
        if let Err(e) = self.deps.settings.apply_safe_from(&cfg, now_secs) {
            tracing::error!(error = %e, "failed to persist onboarding tour completion");
            self.report_error(RecoverableError::PersistSettings(e.to_string()));
            return;
        }
        if let Ok(d) = self.deps.settings.draft_snapshot() {
            let mut s = self.write_view();
            s.settings_draft = d;
        }
    }

    pub fn complete_first_run(&self, now_secs: f64) -> Result<(), String> {
        let apply_status = self
            .deps
            .settings
            .apply_status_snapshot()
            .map_err(|e| e.to_string())?;
        if !matches!(apply_status.state, SettingsApplyState::Applied) {
            let message = match apply_status.state {
                SettingsApplyState::Failed(message) => message,
                _ => "settings have not been applied successfully".to_string(),
            };
            self.report_error(RecoverableError::ApplySettings(message.clone()));
            return Err(message);
        }

        let active = self
            .deps
            .settings
            .active_snapshot()
            .map_err(|e| e.to_string())?;
        let draft = self
            .read_view()
            .first_run_draft
            .clone()
            .ok_or_else(|| "first-run setup is not open".to_string())?;
        if settings_policy::risky_parts_differ(&active, &draft) {
            let message = "first-run settings changed after the last successful apply".to_string();
            self.report_error(RecoverableError::ApplySettings(message.clone()));
            return Err(message);
        }
        if stt_model_status(&active.stt) != ModelReadinessStatus::Ready {
            let message = "speech model is not ready".to_string();
            self.report_error(RecoverableError::ApplySettings(message.clone()));
            return Err(message);
        }
        let vad_path = active.vad.model_path.as_deref().unwrap_or_default();
        if model_status_for_path(vad_path) != ModelReadinessStatus::Ready {
            let message = "voice activity detector model is not ready".to_string();
            self.report_error(RecoverableError::ApplySettings(message.clone()));
            return Err(message);
        }
        if active
            .active_profile_id
            .as_deref()
            .is_none_or(str::is_empty)
        {
            let message = "game profile is not selected".to_string();
            self.report_error(RecoverableError::ApplySettings(message.clone()));
            return Err(message);
        }

        if self.read_view().profile_load.phase != crate::profile_loading::ProfileLoadPhase::Ready
            || self.read_view().selected_profile != active.active_profile_id
        {
            return Err("game profile is not ready".into());
        }
        let mut ui = active.ui.clone();
        ui.first_run_completed = true;
        self.deps
            .settings
            .set_ui_preferences(ui, now_secs)
            .and_then(|()| self.deps.settings.persist_now())
            .map_err(|e| {
                let message = e.to_string();
                self.report_error(RecoverableError::PersistSettings(message.clone()));
                message
            })?;

        let finished = self
            .deps
            .settings
            .active_snapshot()
            .map_err(|e| e.to_string())?;
        self.end_wizard_listening();
        let mut s = self.write_view();
        apply_finish_first_run(&mut s, finished);
        clear_last_error(&mut s);
        Ok(())
    }

    fn update_first_run_draft(&self, mut draft: AppConfig) {
        if draft.stt.engine == SttEngineKind::Sherpa {
            model_catalog::align_sherpa_config(&mut draft.stt.sherpa);
        }
        {
            let mut s = self.write_view();
            apply_update_first_run_draft(&mut s, draft.clone());
        }
        self.refresh_model_statuses_for(&draft);
    }

    fn persist_event_log_filter(&self, filter: EventFilter, now_secs: f64) {
        let Ok(mut cfg) = self.deps.settings.active_snapshot() else {
            return;
        };
        cfg.ui.event_log_filter = (&filter).into();
        if let Err(e) = self.deps.settings.apply_safe_from(&cfg, now_secs) {
            tracing::error!(error = %e, "failed to persist event log filter");
            self.report_error(RecoverableError::EventFilterPersist(e.to_string()));
            return;
        }
        let mut s = self.write_view();
        if let Ok(d) = self.deps.settings.draft_snapshot() {
            s.settings_draft = d;
        }
        apply_event_log_filter(&mut s, filter);
        touch_dock_revision(&mut s);
    }

    fn report_stt_issue(&self, event_id: u64) {
        let events = {
            let s = self.read_view();
            s.events.clone()
        };
        let Ok(config) = self.deps.settings.active_snapshot() else {
            self.report_error(RecoverableError::ProblemReport(
                "active settings are unavailable".into(),
            ));
            return;
        };
        let selected_profile = {
            let s = self.read_view();
            s.selected_profile.clone()
        };
        match write_stt_problem_report(&events, event_id, &config, selected_profile.as_deref()) {
            Ok(path) => {
                tracing::info!(path = %path.display(), "STT problem report saved");
            }
            Err(e) => {
                tracing::error!(error = %e, event_id, "failed to save STT problem report");
                self.report_error(RecoverableError::ProblemReport(e));
            }
        }
    }

    fn persist_side_panel_state(
        &self,
        state: mech_comm_application::dto::SidePanelState,
        now_secs: f64,
    ) {
        let Ok(mut cfg) = self.deps.settings.active_snapshot() else {
            return;
        };
        cfg.ui.side_panel = state;
        if let Err(e) = self.deps.settings.apply_safe_from(&cfg, now_secs) {
            tracing::error!(error = %e, "failed to persist side panel state");
            self.report_error(RecoverableError::SidePanelPersist(e.to_string()));
            return;
        }
        if let Ok(d) = self.deps.settings.draft_snapshot() {
            let mut s = self.write_view();
            s.settings_draft = d;
        }
    }

    fn change_device(&self, device_id: &str, now_secs: f64) {
        let idx = {
            let s = self.read_view();
            s.devices.iter().position(|d| d.id == device_id)
        };
        let Some(idx) = idx else {
            tracing::error!(device_id, "device id not found in current device list");
            self.report_error(RecoverableError::DeviceChange(format!(
                "device {device_id} not found"
            )));
            return;
        };

        let set_result = if let Ok(mut audio) = self.deps.audio.lock() {
            audio
                .set_device(Some(idx as u32))
                .map_err(|e| e.to_string())
        } else {
            Err("audio subsystem unavailable".into())
        };
        if let Err(e) = set_result {
            tracing::error!(error = %e, "failed to change audio device");
            self.report_error(RecoverableError::DeviceChange(e));
            return;
        }

        if let Ok(mut cfg) = self.deps.settings.active_snapshot() {
            cfg.audio.device_id = Some(device_id.to_string());
            if let Err(e) = self.deps.settings.apply_safe_from(&cfg, now_secs) {
                tracing::error!(error = %e, "failed to persist device selection");
                self.report_error(RecoverableError::DevicePersist(e.to_string()));
                return;
            }
        }
        let mut s = self.write_view();
        s.selected_device_id = Some(device_id.to_string());
        drop(s);
        self.clear_recoverable_error();
    }

    fn reload_selected_profile(&self, now_secs: f64) {
        let selected = {
            let s = self.read_view();
            s.selected_profile.clone()
        };
        if let Some(name) = selected {
            self.change_profile(&name, now_secs, false);
            tracing::info!(profile = %name, "profile reloaded");
        }
    }

    pub fn apply_risky_settings(&self, mut draft: AppConfig) -> Result<u64, String> {
        if draft.stt.engine == SttEngineKind::Sherpa {
            model_catalog::align_sherpa_config(&mut draft.stt.sherpa);
        }

        if let Ok(active) = self.deps.settings.active_snapshot() {
            draft.active_profile_id = active.active_profile_id;
        }

        let _submission = self
            .apply_submission
            .lock()
            .map_err(|_| "settings apply submission lock poisoned".to_string())?;

        if self.deps.apply_job.is_running()
            || self.read_view().profile_load.is_loading()
            || self.read_view().pending_language_reload
        {
            self.report_error(RecoverableError::ApplyBusy);
            return Err("settings apply is already running".to_string());
        }

        {
            let s = self.read_view();
            if s.status == PipelineStatus::Running {
                drop(s);
                self.stop_listening();
                self.profile_resume.store(true, Ordering::SeqCst);
            }
        }

        let language_changed = self
            .deps
            .settings
            .active_snapshot()
            .is_ok_and(|active| active.command_language() != draft.command_language());
        if !language_changed {
            self.profile_resume.store(false, Ordering::SeqCst);
        }
        if language_changed {
            self.deps.execute_uc.pause_for_profile();
            self.deps.start_uc.invalidate_session();
            self.write_view().pending_language_reload = true;
        }

        let generation = self.deps.settings.queue_risky_draft(draft).map_err(|e| {
            self.write_view().pending_language_reload = false;
            self.profile_resume.store(false, Ordering::SeqCst);
            self.deps
                .execute_uc
                .finish_profile_load(self.read_view().selected_profile.is_some());
            tracing::error!(error = %e, "failed to queue draft before apply");
            self.report_error(RecoverableError::ApplySettings(e.to_string()));
            e.to_string()
        })?;

        if !self.deps.apply_job.try_spawn({
            let settings = self.deps.settings.clone();
            move || {
                let now = std::time::SystemTime::UNIX_EPOCH
                    .elapsed()
                    .map(|d| d.as_secs_f64())
                    .unwrap_or(0.0);
                settings
                    .apply_risky_draft_sync(now)
                    .err()
                    .map(|e| e.to_string())
            }
        }) {
            self.write_view().pending_language_reload = false;
            self.profile_resume.store(false, Ordering::SeqCst);
            self.deps
                .execute_uc
                .finish_profile_load(self.read_view().selected_profile.is_some());
            let message = "settings apply worker is busy".to_string();
            let _ = self.deps.settings.fail_current_apply(message.clone());
            self.report_error(RecoverableError::ApplyBusy);
            return Err(message);
        }
        Ok(generation)
    }

    fn discard_risky_settings(&self) {
        let _ = self.deps.settings.discard_draft_risky();
        if let Ok(d) = self.deps.settings.draft_snapshot() {
            let mut s = self.write_view();
            sync_discard_draft_to_view(&mut s, d);
        }
    }

    /// Profile ids with human-readable titles for the wizard's profile step.
    pub fn profile_summaries(
        &self,
    ) -> Vec<mech_comm_application::ports::profile_repository::ProfileSummary> {
        self.deps
            .load_profile_uc
            .profile_summaries()
            .unwrap_or_default()
    }

    /// All downloadable models the wizard can offer (empty when the
    /// downloader is unavailable, e.g. `--fake`).
    pub fn model_download_options(&self) -> Vec<crate::model_download::ModelDownloadOptionDto> {
        if self.deps.model_downloader.is_none() {
            return Vec::new();
        }
        mech_comm_application::dto::builtin_model_specs()
            .iter()
            .map(crate::model_download::ModelDownloadOptionDto::from)
            .collect()
    }

    pub fn start_model_download(&self, spec_id: &str) {
        use crate::model_download::{ModelDownloadDto, ModelDownloadPhaseDto};

        let Some(downloader) = self.deps.model_downloader.clone() else {
            self.report_error(RecoverableError::ModelDownload(
                "downloader is not available in this build".into(),
            ));
            return;
        };
        let Some(spec) = mech_comm_application::dto::spec_by_id(spec_id) else {
            self.report_error(RecoverableError::ModelDownload(format!(
                "unknown model id: {spec_id}"
            )));
            return;
        };

        {
            let mut s = self.write_view();
            if s.model_download
                .as_ref()
                .is_some_and(|d| d.phase.is_active())
            {
                tracing::warn!(spec_id, "model download already in progress, ignoring");
                return;
            }
            s.model_download = Some(ModelDownloadDto {
                spec_id: spec.id.to_string(),
                phase: ModelDownloadPhaseDto::Connecting,
                received: 0,
                total: Some(spec.approx_bytes),
                installed_path: None,
                error: None,
            });
        }
        self.download_cancel.store(false, Ordering::SeqCst);

        let view_state = Arc::clone(&self.deps.view_state);
        let cancel = Arc::clone(&self.download_cancel);
        let spec = *spec;
        let spawned = std::thread::Builder::new()
            .name("model-download".into())
            .spawn(move || {
                let progress_view = Arc::clone(&view_state);
                let on_progress: mech_comm_application::ports::ProgressCallback =
                    Box::new(move |p| {
                        let mut s = progress_view.write().unwrap_or_else(|e| e.into_inner());
                        if let Some(d) = s.model_download.as_mut() {
                            d.phase = match p.phase {
                                ModelDownloadPhase::Connecting => ModelDownloadPhaseDto::Connecting,
                                ModelDownloadPhase::Downloading => {
                                    ModelDownloadPhaseDto::Downloading
                                }
                                ModelDownloadPhase::Extracting => ModelDownloadPhaseDto::Extracting,
                            };
                            d.received = p.received;
                            if p.total.is_some() {
                                d.total = p.total;
                            }
                        }
                    });

                let result = downloader.download(
                    &spec,
                    std::path::Path::new("./models"),
                    on_progress,
                    cancel,
                );

                let mut s = view_state.write().unwrap_or_else(|e| e.into_inner());
                if let Some(d) = s.model_download.as_mut() {
                    match result {
                        Ok(path) => {
                            d.phase = ModelDownloadPhaseDto::Done;
                            d.installed_path = Some(path.to_string_lossy().to_string());
                        }
                        Err(e) => {
                            d.phase = ModelDownloadPhaseDto::Failed;
                            d.error = Some(e.to_string());
                        }
                    }
                }
            });
        if let Err(e) = spawned {
            tracing::error!(error = %e, "failed to spawn model download thread");
            let mut s = self.write_view();
            s.model_download = None;
            drop(s);
            self.report_error(RecoverableError::ModelDownload(e.to_string()));
        }
    }

    pub fn cancel_model_download(&self) {
        self.download_cancel.store(true, Ordering::SeqCst);
    }

    #[cfg(test)]
    pub(crate) fn set_model_downloader_for_test(&mut self, downloader: Arc<dyn ModelDownloader>) {
        self.deps.model_downloader = Some(downloader);
    }
}

pub fn spawn_event_processor(
    rx: Receiver<QueuedPipelineEvent>,
    view_state: Arc<SharedViewState>,
    execute_uc: Arc<ExecuteCommandUseCase>,
) {
    spawn_event_processor_with_diagnostics(
        rx,
        view_state,
        execute_uc,
        Arc::new(NoopRuntimeDiagnostics),
    );
}

pub fn spawn_event_processor_with_diagnostics(
    rx: Receiver<QueuedPipelineEvent>,
    view_state: Arc<SharedViewState>,
    execute_uc: Arc<ExecuteCommandUseCase>,
    diagnostics: Arc<dyn RuntimeDiagnostics>,
) {
    std::thread::Builder::new()
        .name("event-processor".into())
        .spawn(move || {
            while let Ok(event) = rx.recv() {
                let mut batch = vec![event];
                while let Ok(e) = rx.try_recv() {
                    batch.push(e);
                    if batch.len() >= MAX_BATCH {
                        break;
                    }
                }

                for queued in &batch {
                    let queue_depth = queued
                        .depth
                        .fetch_sub(1, Ordering::Relaxed)
                        .saturating_sub(1);
                    diagnostics.try_record(DiagnosticEvent::PipelineEvent {
                        event: queued.event.clone(),
                        channel_seq: queued.channel_seq,
                        utterance_id: queued.utterance_id,
                        queue_depth,
                        queue_wait_us: Some(queued.enqueued_at.elapsed().as_micros() as u64),
                    });
                }

                let (texts, blocked_cue) = {
                    let mut s = view_state.write().unwrap_or_else(|e| e.into_inner());
                    let blocked_cue = batch
                        .iter()
                        .any(|ev| matches!(ev.event, PipelineEvent::CommandBlocked { .. }));
                    let mut texts = Vec::new();
                    for queued in &batch {
                        s.push_event(queued.event.clone());
                        if matches!(
                            queued.event,
                            PipelineEvent::PartialText { .. } | PipelineEvent::FinalText { .. }
                        ) && execute_uc
                            .dialogue
                            .as_ref()
                            .is_some_and(|d| d.operator_state().0)
                        {
                            if let Some(entry) = s.events.last_mut() {
                                entry.private = true;
                            }
                        }
                        if let PipelineEvent::FinalText { text, .. } = &queued.event {
                            if queued.session.as_ref().is_none_or(EventSession::is_current) {
                                texts.push((
                                    text.clone(),
                                    queued.utterance_id,
                                    queued.enqueued_at,
                                    s.events.last().map(|e| e.id),
                                ));
                            }
                        }
                        apply_event_to_stages(&mut s, &queued.event);
                    }
                    (texts, blocked_cue)
                };

                if blocked_cue {
                    muted_command_cue::play();
                }

                for (text, utterance_id, final_enqueued_at, event_id) in texts {
                    if let Err(e) = execute_uc.execute_final(
                        &text,
                        utterance_id,
                        Some(final_enqueued_at),
                        event_id,
                    ) {
                        tracing::error!(error = %e, "execute command failed");
                        let mut s = view_state.write().unwrap_or_else(|e| e.into_inner());
                        report_recoverable_error(
                            &mut s,
                            RecoverableError::CommandExecution {
                                text: text.clone(),
                                detail: e.to_string(),
                            },
                        );
                    }
                }
            }
            tracing::info!("event processor thread stopped");
        })
        .expect("failed to spawn event processor thread");
}

fn config_for_status_snapshot(s: &AppViewState) -> AppConfig {
    if s.advanced_settings_open {
        if let Some(d) = &s.advanced_settings_draft {
            return d.clone();
        }
    }
    if s.first_run_wizard_open {
        if let Some(d) = &s.first_run_draft {
            return d.clone();
        }
    }
    s.settings_draft.clone()
}

fn stt_model_path(stt: &SttConfig) -> &str {
    match stt.engine {
        SttEngineKind::Vosk => &stt.model_path,
        SttEngineKind::Sherpa => &stt.sherpa.model_dir,
    }
}

fn stt_model_status(stt: &SttConfig) -> ModelReadinessStatus {
    model_status_for_path(stt_model_path(stt))
}

fn model_status_for_path(path: &str) -> ModelReadinessStatus {
    let path = path.trim();
    if path.is_empty() {
        return ModelReadinessStatus::NotInstalled;
    }
    let p = std::path::Path::new(path);
    if !p.exists() {
        // Suggested install path before download — not corruption.
        return ModelReadinessStatus::NotInstalled;
    }
    match std::fs::metadata(p) {
        Ok(meta) if meta.is_file() => {
            if meta.len() == 0 {
                ModelReadinessStatus::Broken
            } else {
                ModelReadinessStatus::Ready
            }
        }
        Ok(meta) if meta.is_dir() => match std::fs::read_dir(p) {
            Ok(mut entries) => {
                if entries.next().is_some() {
                    ModelReadinessStatus::Ready
                } else {
                    ModelReadinessStatus::Broken
                }
            }
            Err(_) => ModelReadinessStatus::Broken,
        },
        _ => ModelReadinessStatus::Broken,
    }
}

/// True when `path` is empty of meaning or still points at a stock suggested
/// Sherpa install folder (so language switches may safely retarget it).
fn is_known_suggested_sherpa_dir(path: &str) -> bool {
    let normalized = path.replace('\\', "/").trim_end_matches('/').to_string();
    model_catalog::known_sherpa_target_names()
        .iter()
        .any(|folder| {
            let suggested = format!("./models/{folder}").replace('\\', "/");
            normalized == suggested || normalized.ends_with(&format!("/{folder}"))
        })
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, RwLock};

    use mech_comm_application::dto::AppConfig;

    use crate::controller_test_support::{
        test_controller, test_controller_with_apply_job, test_controller_with_downloader,
    };

    use super::*;

    #[test]
    fn model_download_success_reaches_done_with_installed_path() {
        use crate::model_download::ModelDownloadPhaseDto;
        use mech_comm_application::dto::ModelDownloadSpec;
        use mech_comm_application::ports::ProgressCallback;
        use std::path::{Path, PathBuf};

        struct FakeDownloader;
        impl ModelDownloader for FakeDownloader {
            fn download(
                &self,
                spec: &ModelDownloadSpec,
                models_dir: &Path,
                on_progress: ProgressCallback,
                _cancel: Arc<AtomicBool>,
            ) -> mech_comm_domain::AppResult<PathBuf> {
                on_progress(mech_comm_application::ports::ModelDownloadProgress {
                    phase: ModelDownloadPhase::Downloading,
                    received: 10,
                    total: Some(20),
                });
                Ok(models_dir.join(spec.target_name))
            }
        }

        let view_state = Arc::new(RwLock::new(AppViewState::default()));
        let controller =
            test_controller_with_downloader(view_state.clone(), Arc::new(FakeDownloader));

        controller.start_model_download("silero-vad");
        // The worker thread finishes quickly; poll for the terminal state.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            {
                let s = view_state.read().unwrap();
                if let Some(d) = s.model_download.as_ref() {
                    if d.phase == ModelDownloadPhaseDto::Done {
                        assert_eq!(d.spec_id, "silero-vad");
                        assert!(d.installed_path.as_deref().is_some_and(|p| p
                            .replace('\\', "/")
                            .ends_with("models/silero_vad.onnx")));
                        break;
                    }
                }
            }
            assert!(
                std::time::Instant::now() < deadline,
                "download did not reach Done"
            );
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    #[test]
    fn model_download_failure_reports_error_state() {
        use crate::model_download::ModelDownloadPhaseDto;
        use mech_comm_application::dto::ModelDownloadSpec;
        use mech_comm_application::ports::ProgressCallback;
        use std::path::{Path, PathBuf};

        struct FailingDownloader;
        impl ModelDownloader for FailingDownloader {
            fn download(
                &self,
                _spec: &ModelDownloadSpec,
                _models_dir: &Path,
                _on_progress: ProgressCallback,
                _cancel: Arc<AtomicBool>,
            ) -> mech_comm_domain::AppResult<PathBuf> {
                Err(mech_comm_domain::AppError::Other {
                    message: "network down".into(),
                })
            }
        }

        let view_state = Arc::new(RwLock::new(AppViewState::default()));
        let controller =
            test_controller_with_downloader(view_state.clone(), Arc::new(FailingDownloader));

        controller.start_model_download("silero-vad");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            {
                let s = view_state.read().unwrap();
                if let Some(d) = s.model_download.as_ref() {
                    if d.phase == ModelDownloadPhaseDto::Failed {
                        assert!(d
                            .error
                            .as_deref()
                            .is_some_and(|e| e.contains("network down")));
                        break;
                    }
                }
            }
            assert!(
                std::time::Instant::now() < deadline,
                "download did not reach Failed"
            );
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    #[test]
    fn model_download_without_downloader_sets_error_banner() {
        let view_state = Arc::new(RwLock::new(AppViewState::default()));
        let controller = test_controller(view_state.clone());

        controller.start_model_download("silero-vad");

        let s = view_state.read().unwrap();
        assert!(s.model_download.is_none());
        assert!(s.last_error.as_deref().is_some_and(|e| !e.is_empty()));
    }

    #[test]
    fn handle_stop_listening_sets_idle() {
        let view_state = Arc::new(RwLock::new(AppViewState::default()));
        {
            let mut s = view_state.write().unwrap_or_else(|e| e.into_inner());
            s.status = PipelineStatus::Running;
        }
        let controller = test_controller(view_state.clone());

        controller.handle(AppUiCommand::StopListening);

        assert_eq!(view_state.read().unwrap().status, PipelineStatus::Idle);
    }

    #[test]
    fn handle_open_advanced_settings_opens_modal_with_draft() {
        let view_state = Arc::new(RwLock::new(AppViewState::default()));
        let controller = test_controller(view_state.clone());
        let mut cfg = AppConfig::default();
        cfg.keyboard.default_delay_ms = 77;
        controller.settings().apply_safe_from(&cfg, 0.0).unwrap();

        controller.handle(AppUiCommand::OpenAdvancedSettings);

        let s = view_state.read().unwrap();
        assert!(s.advanced_settings_open);
        assert_eq!(
            s.advanced_settings_draft
                .as_ref()
                .unwrap()
                .keyboard
                .default_delay_ms,
            77
        );
    }

    #[test]
    fn handle_persist_event_log_filter_updates_view_filter() {
        let view_state = Arc::new(RwLock::new(AppViewState::default()));
        let controller = test_controller(view_state.clone());
        let filter = EventFilter {
            audio: false,
            speech: true,
            stt: true,
            command: true,
            error: true,
        };

        controller.handle(AppUiCommand::PersistEventLogFilter {
            filter: filter.clone(),
            now_secs: 1.0,
        });

        assert_eq!(view_state.read().unwrap().event_filter, filter);
        let active = controller.settings().active_snapshot().unwrap();
        assert!(!active.ui.event_log_filter.audio);
    }

    #[test]
    fn stt_config_for_status_ignores_closed_modal_draft() {
        let mut s = AppViewState::default();
        s.settings_draft.stt.model_path = "active-path".into();
        let mut modal_draft = AppConfig::default();
        modal_draft.stt.model_path = "stale-modal-path".into();
        s.advanced_settings_draft = Some(modal_draft);
        s.advanced_settings_open = false;

        assert_eq!(config_for_status_snapshot(&s).stt.model_path, "active-path");
    }

    #[test]
    fn stt_config_for_status_uses_open_modal_draft() {
        let mut s = AppViewState::default();
        s.settings_draft.stt.model_path = "active-path".into();
        let mut modal_draft = AppConfig::default();
        modal_draft.stt.model_path = "modal-path".into();
        s.advanced_settings_draft = Some(modal_draft);
        s.advanced_settings_open = true;

        assert_eq!(config_for_status_snapshot(&s).stt.model_path, "modal-path");
    }

    #[test]
    fn change_device_failure_keeps_selection_and_reports_error() {
        use mech_comm_domain::{AppError, AppResult, AudioCaptureMetrics, AudioChunk, AudioDevice};

        struct FailingAudio;

        impl AudioCapture for FailingAudio {
            fn start(
                &mut self,
                _on_audio: Box<dyn FnMut(AudioChunk) + Send + 'static>,
            ) -> AppResult<()> {
                Ok(())
            }
            fn stop(&mut self) -> AppResult<()> {
                Ok(())
            }
            fn set_device(&mut self, _device: Option<u32>) -> AppResult<()> {
                Err(AppError::Audio {
                    msg: "device busy".into(),
                })
            }
            fn list_devices(&self) -> AppResult<Vec<AudioDevice>> {
                Ok(vec![AudioDevice {
                    id: "mic-a".into(),
                    name: "Mic A".into(),
                    is_default: true,
                }])
            }
            fn is_listening(&self) -> bool {
                false
            }
            fn metrics(&self) -> AudioCaptureMetrics {
                AudioCaptureMetrics::default()
            }
        }

        let view_state = Arc::new(RwLock::new(AppViewState::default()));
        {
            let mut s = view_state.write().unwrap_or_else(|e| e.into_inner());
            s.selected_device_id = Some("mic-a".into());
            s.devices = vec![AudioDevice {
                id: "mic-a".into(),
                name: "Mic A".into(),
                is_default: true,
            }];
        }
        let audio: Arc<Mutex<dyn AudioCapture>> = Arc::new(Mutex::new(FailingAudio));
        let controller =
            crate::controller_test_support::test_controller_with_audio(view_state.clone(), audio);

        controller.handle(AppUiCommand::DeviceChanged {
            device_id: "mic-a".into(),
            now_secs: 1.0,
        });

        let s = view_state.read().unwrap();
        assert_eq!(s.selected_device_id.as_deref(), Some("mic-a"));
        assert_eq!(
            s.last_error.as_deref(),
            Some("Не удалось сменить аудиоустройство: audio error: device busy")
        );
    }

    #[test]
    fn handle_dismiss_last_error_clears_banner() {
        let view_state = Arc::new(RwLock::new(AppViewState::default()));
        {
            let mut s = view_state.write().unwrap_or_else(|e| e.into_inner());
            s.last_error = Some("test error".into());
        }
        let controller = test_controller(view_state.clone());

        controller.handle(AppUiCommand::DismissLastError);

        assert!(view_state.read().unwrap().last_error.is_none());
    }

    #[test]
    fn poll_apply_job_success_updates_view_and_keeps_terminal_apply_state() {
        let view_state = Arc::new(RwLock::new(AppViewState::default()));
        let apply_job = ApplyJob::default();
        let controller = test_controller_with_apply_job(view_state.clone(), apply_job.clone());
        let mut draft = AppConfig::default();
        draft.keyboard.default_delay_ms = 55;
        controller
            .settings()
            .queue_risky_draft(draft.clone())
            .unwrap();
        controller.settings().apply_risky_draft_sync(0.0).unwrap();
        apply_job.inject_done_for_test(None);

        controller.poll_apply_job();

        let s = view_state.read().unwrap();
        assert_eq!(
            s.config_save_state,
            mech_comm_application::dto::ConfigSaveState::Saved
        );
        assert_eq!(s.settings_draft.keyboard.default_delay_ms, 55);
        assert_eq!(
            controller.settings().apply_state_snapshot().unwrap(),
            mech_comm_application::dto::SettingsApplyState::Applied
        );
    }

    #[test]
    fn dismiss_first_run_closes_wizard_without_marking_completed() {
        let view_state = Arc::new(RwLock::new(AppViewState::default()));
        let controller = test_controller(view_state.clone());
        let mut cfg = AppConfig::default();
        cfg.ui.first_run_completed = false;
        controller.settings().apply_safe_from(&cfg, 0.0).unwrap();

        controller.handle(AppUiCommand::BeginFirstRunIfNeeded);
        assert!(view_state.read().unwrap().first_run_wizard_open);

        controller.handle(AppUiCommand::DismissFirstRun);

        let s = view_state.read().unwrap();
        assert!(!s.first_run_wizard_open);
        assert!(s.first_run_draft.is_none());
        assert!(
            !controller
                .settings()
                .active_snapshot()
                .unwrap()
                .ui
                .first_run_completed
        );
    }

    #[test]
    fn complete_first_run_requires_ready_applied_models_and_profile() {
        let view_state = Arc::new(RwLock::new(AppViewState::default()));
        let controller = test_controller(view_state.clone());
        let temp = tempfile::tempdir().unwrap();
        let stt_dir = temp.path().join("sherpa");
        let vad_path = temp.path().join("silero_vad.onnx");
        std::fs::create_dir(&stt_dir).unwrap();
        std::fs::write(stt_dir.join("tokens.txt"), b"ok").unwrap();
        std::fs::write(&vad_path, b"vad").unwrap();

        controller.handle(AppUiCommand::BeginFirstRunIfNeeded);
        let mut draft = view_state.read().unwrap().first_run_draft.clone().unwrap();
        draft.stt.sherpa.model_dir = stt_dir.to_string_lossy().into_owned();
        draft.vad.model_path = Some(vad_path.to_string_lossy().into_owned());
        draft.active_profile_id = Some("mw5mercs.default".into());
        controller.settings().apply_safe_from(&draft, 0.0).unwrap();
        controller.handle(AppUiCommand::UpdateFirstRunDraft {
            draft: Box::new(draft.clone()),
        });
        controller.settings().queue_risky_draft(draft).unwrap();
        controller.settings().apply_risky_draft_sync(0.0).unwrap();

        assert!(controller.complete_first_run(1.0).is_err());
        controller.change_profile("mw5mercs.default", 1.0, false);
        crate::profile_loading::tests::wait_for_profile(&controller);
        controller.complete_first_run(1.0).unwrap();

        assert!(!view_state.read().unwrap().first_run_wizard_open);
        assert!(
            controller
                .settings()
                .active_snapshot()
                .unwrap()
                .ui
                .first_run_completed
        );
    }

    #[test]
    fn complete_first_run_rejects_missing_vad_even_after_apply() {
        let view_state = Arc::new(RwLock::new(AppViewState::default()));
        let controller = test_controller(view_state.clone());
        let temp = tempfile::tempdir().unwrap();
        let stt_dir = temp.path().join("sherpa");
        std::fs::create_dir(&stt_dir).unwrap();
        std::fs::write(stt_dir.join("tokens.txt"), b"ok").unwrap();

        controller.handle(AppUiCommand::BeginFirstRunIfNeeded);
        let mut draft = view_state.read().unwrap().first_run_draft.clone().unwrap();
        draft.stt.sherpa.model_dir = stt_dir.to_string_lossy().into_owned();
        draft.vad.model_path = None;
        draft.active_profile_id = Some("mw5mercs.default".into());
        controller.settings().apply_safe_from(&draft, 0.0).unwrap();
        controller.handle(AppUiCommand::UpdateFirstRunDraft {
            draft: Box::new(draft.clone()),
        });
        controller.settings().queue_risky_draft(draft).unwrap();
        controller.settings().apply_risky_draft_sync(0.0).unwrap();

        let error = controller.complete_first_run(1.0).unwrap_err();

        assert!(error.contains("voice activity detector"));
        assert!(view_state.read().unwrap().first_run_wizard_open);
        assert!(
            !controller
                .settings()
                .active_snapshot()
                .unwrap()
                .ui
                .first_run_completed
        );
    }

    #[test]
    fn begin_first_run_if_needed_opens_when_not_completed() {
        let view_state = Arc::new(RwLock::new(AppViewState::default()));
        let controller = test_controller(view_state.clone());
        let mut cfg = AppConfig::default();
        cfg.ui.first_run_completed = false;
        controller.settings().apply_safe_from(&cfg, 0.0).unwrap();

        controller.handle(AppUiCommand::BeginFirstRunIfNeeded);

        assert!(view_state.read().unwrap().first_run_wizard_open);
    }

    #[test]
    fn model_status_missing_path_is_not_installed_not_broken() {
        assert_eq!(
            model_status_for_path(""),
            ModelReadinessStatus::NotInstalled
        );
        assert_eq!(
            model_status_for_path("./models/sherpa-onnx-small-zipformer-ru-2024-09-18"),
            ModelReadinessStatus::NotInstalled
        );
    }

    #[test]
    fn model_status_existing_nonempty_file_is_ready() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("silero_vad.onnx");
        std::fs::write(&file, b"onnx").unwrap();
        assert_eq!(
            model_status_for_path(file.to_str().unwrap()),
            ModelReadinessStatus::Ready
        );
    }

    #[test]
    fn model_status_empty_file_or_dir_is_broken() {
        let dir = tempfile::tempdir().unwrap();
        let empty_file = dir.path().join("empty.onnx");
        std::fs::write(&empty_file, b"").unwrap();
        assert_eq!(
            model_status_for_path(empty_file.to_str().unwrap()),
            ModelReadinessStatus::Broken
        );

        let empty_dir = dir.path().join("empty_model");
        std::fs::create_dir(&empty_dir).unwrap();
        assert_eq!(
            model_status_for_path(empty_dir.to_str().unwrap()),
            ModelReadinessStatus::Broken
        );
    }

    #[test]
    fn complete_onboarding_tour_persists_flag() {
        let view_state = Arc::new(RwLock::new(AppViewState::default()));
        let controller = test_controller(view_state.clone());
        assert!(
            !controller
                .settings()
                .active_snapshot()
                .unwrap()
                .ui
                .onboarding_tour_completed
        );

        controller.handle(AppUiCommand::CompleteOnboardingTour { now_secs: 1.0 });

        assert!(
            controller
                .settings()
                .active_snapshot()
                .unwrap()
                .ui
                .onboarding_tour_completed
        );
        assert!(
            view_state
                .read()
                .unwrap()
                .settings_draft
                .ui
                .onboarding_tour_completed
        );
    }
}
