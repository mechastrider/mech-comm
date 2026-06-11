use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::{Arc, Mutex};

use mech_comm_application::dto::{
    settings_policy, AppConfig, PipelineEvent, SttConfig, SttEngineKind, SttModelStatus,
};
use mech_comm_application::ports::{AudioCapture, EventSink};
use mech_comm_application::use_cases::{
    ExecuteCommandUseCase, LoadPresetUseCase, SettingsUseCase, StartListeningUseCase,
    StopListeningUseCase,
};

use crate::app_ui_command::{
    apply_apply_job_failure, apply_apply_job_success, apply_begin_first_run,
    apply_close_advanced_settings, apply_event_log_filter, apply_finish_first_run,
    apply_open_advanced_settings, apply_start_error, apply_start_running, apply_stop,
    sync_discard_draft_to_view, AppUiCommand,
};
use crate::app_view_state::{
    AppViewState, ApplyJob, EventFilter, PipelineStatus, SharedViewState, StageStatus,
};
use crate::muted_command_cue;

const CHANNEL_BOUND: usize = 500;
const MAX_BATCH: usize = 100;

pub struct ChannelEventSink {
    tx: SyncSender<PipelineEvent>,
}

impl ChannelEventSink {
    pub fn create() -> (Receiver<PipelineEvent>, Arc<Self>) {
        let (tx, rx) = sync_channel(CHANNEL_BOUND);
        (rx, Arc::new(Self { tx }))
    }
}

impl EventSink for ChannelEventSink {
    fn emit(&self, event: PipelineEvent) {
        if let Err(e) = self.tx.try_send(event) {
            tracing::warn!(%e, "event channel full or closed, dropping event");
        }
    }
}

pub struct UiController {
    start_uc: Arc<StartListeningUseCase>,
    stop_uc: Arc<StopListeningUseCase>,
    execute_uc: Arc<ExecuteCommandUseCase>,
    event_sink: Arc<dyn EventSink>,
    audio: Arc<Mutex<dyn AudioCapture>>,
    load_preset_uc: Arc<LoadPresetUseCase>,
    view_state: Arc<SharedViewState>,
    /// Voice-to-keyboard gate (system commands `mute comms` / `unmute comms`).
    voice_input_enabled: Arc<AtomicBool>,
    settings: Arc<SettingsUseCase>,
    apply_job: ApplyJob,
}

impl UiController {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        start_uc: Arc<StartListeningUseCase>,
        stop_uc: Arc<StopListeningUseCase>,
        execute_uc: Arc<ExecuteCommandUseCase>,
        event_sink: Arc<dyn EventSink>,
        audio: Arc<Mutex<dyn AudioCapture>>,
        load_preset_uc: Arc<LoadPresetUseCase>,
        view_state: Arc<SharedViewState>,
        voice_input_enabled: Arc<AtomicBool>,
        settings: Arc<SettingsUseCase>,
        apply_job: ApplyJob,
    ) -> Self {
        Self {
            start_uc,
            stop_uc,
            execute_uc,
            event_sink,
            audio,
            load_preset_uc,
            view_state,
            voice_input_enabled,
            settings,
            apply_job,
        }
    }

    pub fn settings(&self) -> &Arc<SettingsUseCase> {
        &self.settings
    }

    pub fn apply_job(&self) -> &ApplyJob {
        &self.apply_job
    }

    pub fn view_state(&self) -> &Arc<SharedViewState> {
        &self.view_state
    }

    pub fn voice_input_enabled(&self) -> &Arc<AtomicBool> {
        &self.voice_input_enabled
    }

    pub fn handle(&self, command: AppUiCommand) {
        match command {
            AppUiCommand::StartListening => self.start_listening(),
            AppUiCommand::StopListening => self.stop_listening(),
            AppUiCommand::ToggleVoiceInput => self.toggle_voice_input(),
            AppUiCommand::OpenAdvancedSettings => self.open_advanced_settings_modal(),
            AppUiCommand::CloseAdvancedSettings => self.close_advanced_settings_modal(),
            AppUiCommand::BeginFirstRunIfNeeded => self.begin_first_run_if_needed(),
            AppUiCommand::CompleteFirstRun { draft, now_secs } => {
                self.apply_risky_settings(draft);
                self.close_first_run(now_secs);
            }
            AppUiCommand::CloseFirstRun { now_secs } => self.close_first_run(now_secs),
            AppUiCommand::ApplyRiskySettings { draft } => self.apply_risky_settings(draft),
            AppUiCommand::CancelAdvancedSettings => {
                self.discard_risky_settings();
                self.close_advanced_settings_modal();
            }
            AppUiCommand::PresetChanged {
                name,
                now_secs,
                log_switch,
            } => self.change_preset(&name, now_secs, log_switch),
            AppUiCommand::ReloadSelectedPreset { now_secs } => {
                self.reload_selected_preset(now_secs)
            }
            AppUiCommand::DeviceChanged { idx, now_secs } => self.change_device(idx, now_secs),
            AppUiCommand::PersistEventLogFilter { filter, now_secs } => {
                self.persist_event_log_filter(filter, now_secs)
            }
            AppUiCommand::PersistSidePanelState { state, now_secs } => {
                self.persist_side_panel_state(state, now_secs)
            }
        }
    }

    pub fn tick_settings_persist(&self, now_secs: f64) {
        if let Err(e) = self.settings.tick_persist(now_secs) {
            tracing::error!(error = %e, "settings persist tick failed");
        }
        if let Ok(snap) = self.settings.save_state_snapshot() {
            let mut s = self.view_state.write().unwrap();
            s.config_save_state = snap;
        }
    }

    pub fn poll_apply_job(&self) {
        let Some(opt_err) = self.apply_job.poll_done() else {
            return;
        };
        let mut s = self.view_state.write().unwrap();
        match opt_err {
            None => {
                if let Ok(d) = self.settings.draft_snapshot() {
                    apply_apply_job_success(&mut s, d);
                } else {
                    s.config_save_state = mech_comm_application::dto::ConfigSaveState::Saved;
                }
            }
            Some(msg) => apply_apply_job_failure(&mut s, msg),
        }
        let _ = self.settings.reset_apply_state_idle();
    }

    pub fn draft_risky_differs_from_active(&self, draft: &AppConfig) -> bool {
        self.settings
            .active_snapshot()
            .ok()
            .map(|active| settings_policy::risky_parts_differ(&active, draft))
            .unwrap_or(false)
    }

    pub fn refresh_stt_model_status(&self) {
        let stt = self.stt_draft_snapshot();
        self.refresh_stt_model_status_for(&stt);
    }

    pub fn refresh_stt_model_status_for(&self, stt: &SttConfig) -> SttModelStatus {
        let engine = stt.engine;
        let path = match stt.engine {
            SttEngineKind::Vosk => stt.model_path.clone(),
            SttEngineKind::Sherpa => stt.sherpa.model_dir.clone(),
        };
        let status = stt_model_status_for_path(&path);
        tracing::debug!(?engine, path = %path, ?status, "STT model status refreshed");
        let mut s = self.view_state.write().unwrap();
        s.stt_model_status = status;
        status
    }

    fn stt_draft_snapshot(&self) -> SttConfig {
        stt_config_for_status_snapshot(&self.view_state.read().unwrap())
    }

    pub fn refresh_devices(&self) {
        if let Ok(audio) = self.audio.lock() {
            if let Ok(devs) = audio.list_devices() {
                let mut s = self.view_state.write().unwrap();
                s.devices = devs.iter().map(|d| d.name.clone()).collect();
                s.device_ids = devs.iter().map(|d| d.id.clone()).collect();
            }
        }
    }

    /// After [`Self::refresh_devices`] and [`Self::refresh_presets`], mirrors persisted
    /// [`mech_comm_application::dto::AppConfig`] into the UI: draft snapshot, microphone
    /// selection + backend `set_device`, active preset buffers, STT path status.
    pub fn sync_view_from_persisted_settings(&self, now_secs: f64) {
        let _ = self.settings.sync_draft_from_active();
        if let Ok(d) = self.settings.draft_snapshot() {
            let event_filter = EventFilter::from(d.ui.event_log_filter);
            let mut s = self.view_state.write().unwrap();
            s.settings_draft = d;
            s.event_filter = event_filter;
        }

        if let Ok(cfg) = self.settings.active_snapshot() {
            if let Some(ref saved_id) = cfg.audio.device_id {
                let idx = {
                    let s = self.view_state.read().unwrap();
                    s.device_ids.iter().position(|id| id == saved_id)
                };
                if let Some(idx) = idx {
                    if let Ok(mut audio) = self.audio.lock() {
                        if let Err(e) = audio.set_device(Some(idx as u32)) {
                            tracing::warn!(error = %e, "failed to restore saved audio device");
                        } else {
                            let mut s = self.view_state.write().unwrap();
                            s.selected_device = Some(idx);
                        }
                    }
                } else {
                    tracing::warn!(
                        device_id = %saved_id,
                        "saved audio device_id not found in current device list"
                    );
                }
            }

            if let Some(name) = cfg.active_preset_id.as_deref() {
                self.change_preset(name, now_secs, false);
            }
        }

        self.refresh_stt_model_status();
        if let Ok(snap) = self.settings.save_state_snapshot() {
            let mut s = self.view_state.write().unwrap();
            s.config_save_state = snap;
        }
    }

    pub fn refresh_presets(&self) {
        if let Ok(names) = self.load_preset_uc.list_presets() {
            let mut s = self.view_state.write().unwrap();
            s.presets = names;
        }
    }

    pub fn refresh_metrics(&self) {
        if let Ok(audio) = self.audio.lock() {
            let m = audio.metrics();
            drop(audio);
            let mut s = self.view_state.write().unwrap();
            s.metrics.dropped_chunks = m.dropped;
            s.metrics.audio_level = (m.last_rms * 18.0).clamp(0.0, 1.0);
        }
    }

    fn start_listening(&self) {
        match self.start_uc.execute() {
            Ok(()) => {
                let mut s = self.view_state.write().unwrap();
                apply_start_running(&mut s);
            }
            Err(e) => {
                tracing::error!(error = %e, "failed to start pipeline");
                let mut s = self.view_state.write().unwrap();
                apply_start_error(&mut s, e.to_string());
            }
        }
    }

    fn stop_listening(&self) {
        if let Err(e) = self.stop_uc.execute() {
            tracing::error!(error = %e, "failed to stop pipeline");
        }
        let mut s = self.view_state.write().unwrap();
        apply_stop(&mut s);
    }

    fn toggle_voice_input(&self) {
        let was_enabled = self
            .voice_input_enabled
            .fetch_xor(true, std::sync::atomic::Ordering::SeqCst);
        tracing::info!(enabled = !was_enabled, "voice command channel toggled");
    }

    fn open_advanced_settings_modal(&self) {
        let _ = self.settings.sync_draft_from_active();
        if let Ok(d) = self.settings.draft_snapshot() {
            let mut s = self.view_state.write().unwrap();
            apply_open_advanced_settings(&mut s, d);
        }
    }

    fn close_advanced_settings_modal(&self) {
        let mut s = self.view_state.write().unwrap();
        apply_close_advanced_settings(&mut s);
    }

    fn begin_first_run_if_needed(&self) {
        let need = self
            .settings
            .active_snapshot()
            .map(|c| !c.ui.first_run_completed)
            .unwrap_or(true);
        if !need {
            return;
        }
        let _ = self.settings.sync_draft_from_active();
        if let Ok(d) = self.settings.draft_snapshot() {
            let mut s = self.view_state.write().unwrap();
            apply_begin_first_run(&mut s, d);
        }
    }

    fn close_first_run(&self, now_secs: f64) {
        let mut ui = self
            .settings
            .active_snapshot()
            .map(|c| c.ui)
            .unwrap_or_default();
        ui.first_run_completed = true;
        let _ = self.settings.set_ui_preferences(ui, now_secs);
        let mut s = self.view_state.write().unwrap();
        if let Ok(d) = self.settings.draft_snapshot() {
            apply_finish_first_run(&mut s, d);
        } else {
            let mut draft = s.settings_draft.clone();
            draft.ui.first_run_completed = true;
            apply_finish_first_run(&mut s, draft);
        }
    }

    fn persist_event_log_filter(&self, filter: EventFilter, now_secs: f64) {
        let Ok(mut cfg) = self.settings.active_snapshot() else {
            return;
        };
        cfg.ui.event_log_filter = (&filter).into();
        if let Err(e) = self.settings.apply_safe_from(&cfg, now_secs) {
            tracing::error!(error = %e, "failed to persist event log filter");
            return;
        }
        let mut s = self.view_state.write().unwrap();
        if let Ok(d) = self.settings.draft_snapshot() {
            s.settings_draft = d;
        }
        apply_event_log_filter(&mut s, filter);
    }

    fn persist_side_panel_state(
        &self,
        state: mech_comm_application::dto::SidePanelState,
        now_secs: f64,
    ) {
        let Ok(mut cfg) = self.settings.active_snapshot() else {
            return;
        };
        cfg.ui.side_panel = state;
        if let Err(e) = self.settings.apply_safe_from(&cfg, now_secs) {
            tracing::error!(error = %e, "failed to persist side panel state");
            return;
        }
        if let Ok(d) = self.settings.draft_snapshot() {
            let mut s = self.view_state.write().unwrap();
            s.settings_draft = d;
        }
    }

    fn change_device(&self, idx: usize, now_secs: f64) {
        if let Ok(mut audio) = self.audio.lock() {
            if let Err(e) = audio.set_device(Some(idx as u32)) {
                tracing::error!(error = %e, "failed to change audio device");
            }
        }
        let device_id = {
            let s = self.view_state.read().unwrap();
            s.device_ids.get(idx).cloned()
        };
        if let Ok(mut cfg) = self.settings.active_snapshot() {
            cfg.audio.device_id = device_id;
            if let Err(e) = self.settings.apply_safe_from(&cfg, now_secs) {
                tracing::error!(error = %e, "failed to persist device selection");
            }
        }
        let mut s = self.view_state.write().unwrap();
        s.selected_device = Some(idx);
    }

    fn change_preset(&self, name: &str, now_secs: f64, log_switch: bool) {
        let prev_preset = {
            let s = self.view_state.read().unwrap();
            s.selected_preset.clone()
        };
        let selection_changed = prev_preset.as_deref() != Some(name);

        let outcome = self.load_preset_uc.execute(name);
        if outcome.schemas_loaded {
            let mut s = self.view_state.write().unwrap();
            s.selected_preset = Some(name.to_string());
        }
        if outcome.preset_ready() {
            if let Ok(mut cfg) = self.settings.active_snapshot() {
                cfg.active_preset_id = Some(name.to_string());
                if let Err(e) = self.settings.apply_safe_from(&cfg, now_secs) {
                    tracing::error!(error = %e, "failed to persist preset selection");
                }
            }
        }

        if log_switch && selection_changed && outcome.preset_ready() {
            tracing::info!(preset = %name, "preset changed");
            self.event_sink.emit(PipelineEvent::PresetChanged {
                preset_id: name.to_string(),
            });
        }
    }

    fn reload_selected_preset(&self, now_secs: f64) {
        let selected = {
            let s = self.view_state.read().unwrap();
            s.selected_preset.clone()
        };
        if let Some(name) = selected {
            self.change_preset(&name, now_secs, false);
            tracing::info!(preset = %name, "preset reloaded");
        }
    }

    fn apply_risky_settings(&self, draft: AppConfig) {
        {
            let s = self.view_state.read().unwrap();
            if s.status == PipelineStatus::Running {
                drop(s);
                self.stop_listening();
            }
        }

        if let Err(e) = self.settings.set_draft(draft) {
            tracing::error!(error = %e, "failed to set draft before apply");
            return;
        }

        if !self.apply_job.try_spawn({
            let settings = self.settings.clone();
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
            return;
        }
    }

    fn discard_risky_settings(&self) {
        let _ = self.settings.discard_draft_risky();
        if let Ok(d) = self.settings.draft_snapshot() {
            let mut s = self.view_state.write().unwrap();
            sync_discard_draft_to_view(&mut s, d);
        }
    }
}

pub fn spawn_event_processor(
    rx: Receiver<PipelineEvent>,
    view_state: Arc<SharedViewState>,
    execute_uc: Arc<ExecuteCommandUseCase>,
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

                let (texts, blocked_cue) = {
                    let mut s = view_state.write().unwrap();
                    let blocked_cue = batch
                        .iter()
                        .any(|ev| matches!(ev, PipelineEvent::CommandBlocked { .. }));
                    for ev in &batch {
                        s.push_event(ev.clone());
                        apply_event_to_stages(&mut s, ev);
                    }
                    let texts: Vec<String> = batch
                        .iter()
                        .filter_map(|ev| match ev {
                            PipelineEvent::FinalText { text, .. } => Some(text.clone()),
                            _ => None,
                        })
                        .collect();
                    (texts, blocked_cue)
                };

                if blocked_cue {
                    muted_command_cue::play();
                }

                for text in texts {
                    if let Err(e) = execute_uc.execute(&text) {
                        tracing::error!(error = %e, "execute command failed");
                    }
                }
            }
            tracing::info!("event processor thread stopped");
        })
        .expect("failed to spawn event processor thread");
}

fn stt_config_for_status_snapshot(s: &AppViewState) -> SttConfig {
    if s.advanced_settings_open {
        if let Some(d) = &s.advanced_settings_draft {
            return d.stt.clone();
        }
    }
    if s.first_run_wizard_open {
        if let Some(d) = &s.first_run_draft {
            return d.stt.clone();
        }
    }
    s.settings_draft.stt.clone()
}

fn stt_model_status_for_path(path: &str) -> mech_comm_application::dto::SttModelStatus {
    if path.trim().is_empty() {
        mech_comm_application::dto::SttModelStatus::NotInstalled
    } else if std::path::Path::new(path).exists() {
        mech_comm_application::dto::SttModelStatus::Ready
    } else {
        mech_comm_application::dto::SttModelStatus::Broken
    }
}

fn apply_event_to_stages(s: &mut AppViewState, event: &PipelineEvent) {
    match event {
        PipelineEvent::AudioStarted { .. } => {
            s.stages.mic = StageStatus::Ok;
        }
        PipelineEvent::AudioStopped => {
            s.stages.reset_all();
        }
        PipelineEvent::SpeechStart { .. } => {
            s.stages.vad = StageStatus::Ok;
        }
        PipelineEvent::SpeechEnd { .. } => {
            s.stages.vad = StageStatus::Idle;
        }
        PipelineEvent::PartialText { .. } => {
            s.stages.stt = StageStatus::Ok;
        }
        PipelineEvent::FinalText { latency_ms, .. } => {
            s.stages.stt = StageStatus::Ok;
            s.metrics.push_latency(*latency_ms);
        }
        PipelineEvent::CommandRecognized { .. } | PipelineEvent::CommandBlocked { .. } => {
            s.stages.input = StageStatus::Ok;
        }
        PipelineEvent::CommandExecuted { .. } => {
            s.stages.input = StageStatus::Ok;
            s.metrics.command_count += 1;
        }
        PipelineEvent::Error { source, context } => {
            s.metrics.error_count += 1;
            let msg = context.clone();
            match source.as_str() {
                "audio" => s.stages.mic = StageStatus::Error(msg),
                "vad" => s.stages.vad = StageStatus::Error(msg),
                "stt" => s.stages.stt = StageStatus::Error(msg),
                "keyboard" => s.stages.input = StageStatus::Error(msg),
                _ => {}
            }
        }
        PipelineEvent::PresetChanged { .. } => {}
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, RwLock};

    use mech_comm_application::dto::AppConfig;

    use crate::controller_test_support::{test_controller, test_controller_with_apply_job};

    use super::*;

    #[test]
    fn handle_stop_listening_sets_idle() {
        let view_state = Arc::new(RwLock::new(AppViewState::default()));
        {
            let mut s = view_state.write().unwrap();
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

        assert_eq!(stt_config_for_status_snapshot(&s).model_path, "active-path");
    }

    #[test]
    fn stt_config_for_status_uses_open_modal_draft() {
        let mut s = AppViewState::default();
        s.settings_draft.stt.model_path = "active-path".into();
        let mut modal_draft = AppConfig::default();
        modal_draft.stt.model_path = "modal-path".into();
        s.advanced_settings_draft = Some(modal_draft);
        s.advanced_settings_open = true;

        assert_eq!(stt_config_for_status_snapshot(&s).model_path, "modal-path");
    }

    #[test]
    fn apply_event_to_stages_audio_lifecycle() {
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

        apply_event_to_stages(&mut s, &PipelineEvent::AudioStopped);
        assert_eq!(s.stages.mic, StageStatus::Idle);
        assert_eq!(s.stages.vad, StageStatus::Idle);
    }

    #[test]
    fn apply_event_to_stages_stt_and_command_metrics() {
        let mut s = AppViewState::default();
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
            &PipelineEvent::CommandExecuted {
                schema_id: "fire".into(),
                action: "tap F".into(),
            },
        );
        assert_eq!(s.metrics.command_count, 1);
    }

    #[test]
    fn apply_event_to_stages_errors_target_stage() {
        let mut s = AppViewState::default();
        apply_event_to_stages(
            &mut s,
            &PipelineEvent::Error {
                source: "stt".into(),
                context: "model missing".into(),
            },
        );
        assert_eq!(s.stages.stt, StageStatus::Error("model missing".into()));
        assert_eq!(s.metrics.error_count, 1);

        apply_event_to_stages(
            &mut s,
            &PipelineEvent::Error {
                source: "unknown".into(),
                context: "ignored".into(),
            },
        );
        assert_eq!(s.metrics.error_count, 2);
        assert_eq!(s.stages.mic, StageStatus::Idle);
    }

    #[test]
    fn poll_apply_job_success_updates_saved_state_and_draft() {
        let view_state = Arc::new(RwLock::new(AppViewState::default()));
        let apply_job = ApplyJob::default();
        let controller = test_controller_with_apply_job(view_state.clone(), apply_job.clone());
        let mut draft = AppConfig::default();
        draft.keyboard.default_delay_ms = 55;
        controller.settings().set_draft(draft.clone()).unwrap();
        apply_job.inject_done_for_test(None);

        controller.poll_apply_job();

        let s = view_state.read().unwrap();
        assert_eq!(
            s.config_save_state,
            mech_comm_application::dto::ConfigSaveState::Saved
        );
        assert_eq!(s.settings_draft.keyboard.default_delay_ms, 55);
    }

    #[test]
    fn poll_apply_job_failure_sets_failed_state() {
        let view_state = Arc::new(RwLock::new(AppViewState::default()));
        let apply_job = ApplyJob::default();
        let controller = test_controller_with_apply_job(view_state.clone(), apply_job.clone());
        apply_job.inject_done_for_test(Some("disk full".into()));

        controller.poll_apply_job();

        assert_eq!(
            view_state.read().unwrap().config_save_state,
            mech_comm_application::dto::ConfigSaveState::Failed("disk full".into())
        );
    }
}
