use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::{Arc, Mutex, RwLock};

use mech_comm_application::dto::PipelineEvent;
use mech_comm_application::ports::{AudioCapture, EventSink, PresetRepository};
use mech_comm_application::use_cases::{
    ExecuteCommandUseCase, StartListeningUseCase, StopListeningUseCase,
};
use mech_comm_domain::{CommandNode, CommandSchema};
use mech_comm_infrastructure::command::{merge_nodes_with_system, merge_schemas_with_system};

use crate::app_view_state::{AppViewState, PipelineStatus, SharedViewState, StageStatus};

const CHANNEL_BOUND: usize = 500;

/// Shared preset data: flat leaf schemas for execution lookup and command tree for compound matching.
#[derive(Clone)]
pub struct PresetBuffers {
    pub schemas: Arc<RwLock<Vec<CommandSchema>>>,
    pub command_nodes: Arc<RwLock<Vec<CommandNode>>>,
}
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
    audio: Arc<Mutex<dyn AudioCapture>>,
    preset_repo: Arc<dyn PresetRepository>,
    preset_buffers: PresetBuffers,
    view_state: Arc<SharedViewState>,
    /// Voice-to-keyboard gate (system commands `disable_mechcomm` / `enable_mechcomm`).
    voice_input_enabled: Arc<AtomicBool>,
}

impl UiController {
    pub fn new(
        start_uc: Arc<StartListeningUseCase>,
        stop_uc: Arc<StopListeningUseCase>,
        execute_uc: Arc<ExecuteCommandUseCase>,
        audio: Arc<Mutex<dyn AudioCapture>>,
        preset_repo: Arc<dyn PresetRepository>,
        preset_buffers: PresetBuffers,
        view_state: Arc<SharedViewState>,
        voice_input_enabled: Arc<AtomicBool>,
    ) -> Self {
        Self {
            start_uc,
            stop_uc,
            execute_uc,
            audio,
            preset_repo,
            preset_buffers,
            view_state,
            voice_input_enabled,
        }
    }

    pub fn view_state(&self) -> &Arc<SharedViewState> {
        &self.view_state
    }

    pub fn voice_input_enabled(&self) -> &Arc<AtomicBool> {
        &self.voice_input_enabled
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
                s.status = PipelineStatus::Running;
            }
            Err(e) => {
                tracing::error!(error = %e, "failed to start pipeline");
                let mut s = self.view_state.write().unwrap();
                s.status = PipelineStatus::Error(e.to_string());
            }
        }
    }

    pub fn on_stop_clicked(&self) {
        if let Err(e) = self.stop_uc.execute() {
            tracing::error!(error = %e, "failed to stop pipeline");
        }
        let mut s = self.view_state.write().unwrap();
        s.status = PipelineStatus::Idle;
        s.stages.reset_all();
    }

    pub fn on_device_changed(&self, idx: usize) {
        if let Ok(mut audio) = self.audio.lock() {
            if let Err(e) = audio.set_device(Some(idx as u32)) {
                tracing::error!(error = %e, "failed to change audio device");
            }
        }
        let mut s = self.view_state.write().unwrap();
        s.selected_device = Some(idx);
    }

    pub fn on_preset_changed(&self, name: &str) {
        match self.preset_repo.load_preset(name) {
            Ok(new_schemas) => {
                let merged = merge_schemas_with_system(new_schemas);
                if let Ok(mut guard) = self.preset_buffers.schemas.write() {
                    *guard = merged;
                }
                let mut s = self.view_state.write().unwrap();
                s.selected_preset = Some(name.to_string());
            }
            Err(e) => {
                tracing::error!(error = %e, "failed to load preset");
            }
        }
        match self.preset_repo.load_preset_nodes(name) {
            Ok(nodes) => {
                let merged = merge_nodes_with_system(nodes);
                if let Ok(mut guard) = self.preset_buffers.command_nodes.write() {
                    *guard = merged;
                }
            }
            Err(e) => {
                tracing::error!(error = %e, "failed to load preset command tree");
                if let Ok(mut guard) = self.preset_buffers.command_nodes.write() {
                    guard.clear();
                }
            }
        }
    }

    pub fn refresh_devices(&self) {
        if let Ok(audio) = self.audio.lock() {
            if let Ok(devs) = audio.list_devices() {
                let mut s = self.view_state.write().unwrap();
                s.devices = devs.into_iter().map(|d| d.name).collect();
            }
        }
    }

    pub fn refresh_presets(&self) {
        if let Ok(names) = self.preset_repo.list_presets() {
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

                let texts: Vec<String> = {
                    let mut s = view_state.write().unwrap();
                    for ev in &batch {
                        s.push_event(ev.clone());
                        apply_event_to_stages(&mut s, ev);
                    }
                    batch
                        .iter()
                        .filter_map(|ev| match ev {
                            PipelineEvent::FinalText { text, .. } => Some(text.clone()),
                            _ => None,
                        })
                        .collect()
                };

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
        PipelineEvent::CommandRecognized { .. } => {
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
    }
}
