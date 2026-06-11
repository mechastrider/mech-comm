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
            AppUiCommand::StartListening => self.on_start_clicked(),
            AppUiCommand::StopListening => self.on_stop_clicked(),
            AppUiCommand::ToggleVoiceInput => self.toggle_voice_input_enabled(),
            AppUiCommand::OpenAdvancedSettings => self.open_advanced_settings(),
            AppUiCommand::CloseAdvancedSettings => self.close_advanced_settings(),
            AppUiCommand::BeginFirstRunIfNeeded => self.begin_first_run_if_needed(),
            AppUiCommand::FinishFirstRun { now_secs } => self.finish_first_run(now_secs),
            AppUiCommand::DismissFirstRun { now_secs } => self.dismiss_first_run(now_secs),
            AppUiCommand::ApplyRiskySettings { draft } => self.on_apply_risky_clicked(draft),
            AppUiCommand::DiscardRiskySettings => self.on_discard_risky_clicked(),
            AppUiCommand::PresetChanged {
                name,
                now_secs,
                log_switch,
            } => self.on_preset_changed(&name, now_secs, log_switch),
            AppUiCommand::ReloadSelectedPreset { now_secs } => {
                self.reload_selected_preset(now_secs)
            }
            AppUiCommand::DeviceChanged { idx, now_secs } => self.on_device_changed(idx, now_secs),
            AppUiCommand::PersistEventLogFilter { filter, now_secs } => {
                self.persist_event_log_filter(&filter, now_secs);
                let mut s = self.view_state.write().unwrap();
                apply_event_log_filter(&mut s, filter);
            }
            AppUiCommand::PersistSidePanelState { state, now_secs } => {
                self.persist_side_panel_state(&state, now_secs)
            }
            AppUiCommand::ExecuteText { text } => self.execute_text(&text),
        }
    }

    pub fn toggle_voice_input_enabled(&self) {
        let was_enabled = self
            .voice_input_enabled
            .fetch_xor(true, std::sync::atomic::Ordering::SeqCst);
        tracing::info!(enabled = !was_enabled, "voice command channel toggled");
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

    pub fn open_advanced_settings(&self) {
        let _ = self.settings.sync_draft_from_active();
        if let Ok(d) = self.settings.draft_snapshot() {
            let mut s = self.view_state.write().unwrap();
            apply_open_advanced_settings(&mut s, d);
        }
    }

    pub fn close_advanced_settings(&self) {
        let mut s = self.view_state.write().unwrap();
        apply_close_advanced_settings(&mut s);
    }

    pub fn draft_risky_differs_from_active(&self, draft: &AppConfig) -> bool {
        self.settings
            .active_snapshot()
            .ok()
            .map(|active| settings_policy::risky_parts_differ(&active, draft))
            .unwrap_or(false)
    }

    pub fn begin_first_run_if_needed(&self) {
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

    pub fn finish_first_run(&self, now_secs: f64) {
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

    /// Persists event log filter toggles into [`AppConfig::ui`] (debounced save via [`SettingsUseCase::tick_persist`]).
    pub fn persist_event_log_filter(&self, filter: &EventFilter, now_secs: f64) {
        let Ok(mut cfg) = self.settings.active_snapshot() else {
            return;
        };
        cfg.ui.event_log_filter = filter.into();
        if let Err(e) = self.settings.apply_safe_from(&cfg, now_secs) {
            tracing::error!(error = %e, "failed to persist event log filter");
            return;
        }
        if let Ok(d) = self.settings.draft_snapshot() {
            let mut s = self.view_state.write().unwrap();
            s.settings_draft = d;
        }
    }

    /// Persists side-panel state (collapsed flag + section open/close) into [`AppConfig::ui`].
    pub fn persist_side_panel_state(
        &self,
        state: &mech_comm_application::dto::SidePanelState,
        now_secs: f64,
    ) {
        let Ok(mut cfg) = self.settings.active_snapshot() else {
            return;
        };
        cfg.ui.side_panel = *state;
        if let Err(e) = self.settings.apply_safe_from(&cfg, now_secs) {
            tracing::error!(error = %e, "failed to persist side panel state");
            return;
        }
        if let Ok(d) = self.settings.draft_snapshot() {
            let mut s = self.view_state.write().unwrap();
            s.settings_draft = d;
        }
    }

    pub fn dismiss_first_run(&self, now_secs: f64) {
        self.finish_first_run(now_secs);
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

    pub fn execute_text(&self, text: &str) {
        if let Err(e) = self.execute_uc.execute(text) {
            tracing::error!(error = %e, "manual execute failed");
        }
    }

    pub fn on_start_clicked(&self) {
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

    pub fn on_stop_clicked(&self) {
        if let Err(e) = self.stop_uc.execute() {
            tracing::error!(error = %e, "failed to stop pipeline");
        }
        let mut s = self.view_state.write().unwrap();
        apply_stop(&mut s);
    }

    pub fn on_device_changed(&self, idx: usize, now_secs: f64) {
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

    pub fn on_preset_changed(&self, name: &str, now_secs: f64, log_switch: bool) {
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

    pub fn reload_selected_preset(&self, now_secs: f64) {
        let selected = {
            let s = self.view_state.read().unwrap();
            s.selected_preset.clone()
        };
        if let Some(name) = selected {
            self.on_preset_changed(&name, now_secs, false);
            tracing::info!(preset = %name, "preset reloaded");
        }
    }

    pub fn on_apply_risky_clicked(&self, draft: AppConfig) {
        {
            let s = self.view_state.read().unwrap();
            if s.status == PipelineStatus::Running {
                drop(s);
                self.on_stop_clicked();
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

    pub fn on_discard_risky_clicked(&self) {
        let _ = self.settings.discard_draft_risky();
        if let Ok(d) = self.settings.draft_snapshot() {
            let mut s = self.view_state.write().unwrap();
            sync_discard_draft_to_view(&mut s, d);
        }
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
                self.on_preset_changed(name, now_secs, false);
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
    use std::sync::atomic::AtomicBool;
    use std::sync::{Arc, Mutex, RwLock};

    use mech_comm_application::dto::AppConfig;
    use mech_comm_application::ports::{
        AudioCapture, Clock, CommandAnalyzer, EventSink, IdentityPresetComposition,
        KeyboardController, MemoryConfigRepository, NoopRiskySettingsExecutor,
        NoopSystemCommandEffects, PresetRepository, SttEngine, VoiceActivityDetector,
    };
    use mech_comm_application::use_cases::{
        ExecuteCommandOptions, ExecuteCommandUseCase, LoadPresetUseCase, PresetBuffers,
        SettingsUseCase, StopListeningUseCase,
    };
    use mech_comm_domain::VadResult;
    use mech_comm_domain::{AppResult, AudioCaptureMetrics, AudioChunk, RecognitionResult};

    use super::*;

    struct NoopKeyboard;

    impl KeyboardController for NoopKeyboard {
        fn tap(&self, _key: &str) -> AppResult<()> {
            Ok(())
        }
        fn press(&self, _key: &str) -> AppResult<()> {
            Ok(())
        }
        fn release(&self, _key: &str) -> AppResult<()> {
            Ok(())
        }
        fn combo(&self, _keys: &[String]) -> AppResult<()> {
            Ok(())
        }
        fn hold(&self, _key: &str, _duration_ms: u64) -> AppResult<()> {
            Ok(())
        }
    }

    struct NoopAnalyzer;

    impl CommandAnalyzer for NoopAnalyzer {
        fn analyze(&self, _words: &[String]) -> Vec<mech_comm_domain::RecognizedCommand> {
            vec![]
        }
    }

    struct EmptyPresetRepo;

    impl PresetRepository for EmptyPresetRepo {
        fn load_preset(&self, _name: &str) -> AppResult<Vec<mech_comm_domain::CommandSchema>> {
            Ok(vec![])
        }
        fn list_presets(&self) -> AppResult<Vec<String>> {
            Ok(vec![])
        }
        fn save_preset(
            &self,
            _name: &str,
            _schemas: &[mech_comm_domain::CommandSchema],
        ) -> AppResult<()> {
            Ok(())
        }
    }

    struct NoopStt;

    impl SttEngine for NoopStt {
        fn start_streaming(
            &mut self,
            _on_result: Box<dyn FnMut(RecognitionResult) + Send + 'static>,
        ) -> AppResult<()> {
            Ok(())
        }
        fn process_audio(&mut self, _chunk: AudioChunk) -> AppResult<()> {
            Ok(())
        }
        fn finalize_utterance(&mut self) -> AppResult<()> {
            Ok(())
        }
        fn stop_streaming(&mut self) -> AppResult<()> {
            Ok(())
        }
        fn is_streaming(&self) -> bool {
            false
        }
        fn set_command_grammar_phrases(&mut self, _phrases: Vec<String>) -> AppResult<()> {
            Ok(())
        }
    }

    struct FixedClock(u64);

    impl Clock for FixedClock {
        fn now_ms(&self) -> u64 {
            self.0
        }
    }

    struct IdleVad;

    impl VoiceActivityDetector for IdleVad {
        fn process_chunk(&mut self, _chunk: &AudioChunk) -> Vec<VadResult> {
            vec![]
        }
        fn reset(&mut self) {}
    }

    struct IdleAudio;

    impl AudioCapture for IdleAudio {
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
            Ok(())
        }
        fn list_devices(&self) -> AppResult<Vec<mech_comm_domain::AudioDevice>> {
            Ok(vec![])
        }
        fn is_listening(&self) -> bool {
            false
        }
        fn metrics(&self) -> AudioCaptureMetrics {
            AudioCaptureMetrics::default()
        }
    }

    struct RecordingSink {
        events: Mutex<Vec<PipelineEvent>>,
    }

    impl RecordingSink {
        fn new() -> Arc<Self> {
            Arc::new(Self {
                events: Mutex::new(Vec::new()),
            })
        }
    }

    impl EventSink for RecordingSink {
        fn emit(&self, event: PipelineEvent) {
            self.events.lock().unwrap().push(event);
        }
    }

    fn test_controller(view_state: Arc<SharedViewState>) -> UiController {
        let sink = RecordingSink::new();
        let audio: Arc<Mutex<dyn AudioCapture>> = Arc::new(Mutex::new(IdleAudio));
        let stt: Arc<Mutex<Box<dyn SttEngine>>> = Arc::new(Mutex::new(Box::new(NoopStt)));
        let settings = Arc::new(SettingsUseCase::new(
            Arc::new(MemoryConfigRepository::new(AppConfig::default())),
            Arc::new(NoopRiskySettingsExecutor),
            AppConfig::default(),
        ));
        let load_preset_uc = Arc::new(LoadPresetUseCase::new(
            Arc::new(EmptyPresetRepo),
            Arc::new(IdentityPresetComposition),
            PresetBuffers {
                schemas: Arc::new(RwLock::new(vec![])),
                command_nodes: Arc::new(RwLock::new(vec![])),
            },
            stt.clone(),
        ));
        let voice_input_enabled = Arc::new(AtomicBool::new(true));
        let execute_uc = Arc::new(ExecuteCommandUseCase::new(
            Arc::new(NoopKeyboard),
            Arc::new(NoopAnalyzer),
            sink.clone(),
            Arc::new(RwLock::new(vec![])),
            ExecuteCommandOptions::default(),
            voice_input_enabled.clone(),
            Arc::new(NoopSystemCommandEffects),
        ));
        let vad: Arc<Mutex<Box<dyn VoiceActivityDetector>>> =
            Arc::new(Mutex::new(Box::new(IdleVad)));
        let stop_uc = Arc::new(StopListeningUseCase::new(
            audio.clone(),
            stt.clone(),
            sink.clone(),
        ));
        let start_uc = Arc::new(StartListeningUseCase::new(
            audio.clone(),
            vad,
            stt.clone(),
            sink.clone(),
            Arc::new(FixedClock(0)),
        ));

        UiController::new(
            start_uc,
            stop_uc,
            execute_uc,
            sink,
            audio,
            load_preset_uc,
            view_state,
            voice_input_enabled,
            settings,
            ApplyJob::default(),
        )
    }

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
}
