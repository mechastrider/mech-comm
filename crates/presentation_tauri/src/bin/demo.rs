//! Standalone demo of the Tauri UI wired to noop adapters (no audio/STT/keyboard).
//!
//! Lets the webview frontend run without the real composition root (bootstrap),
//! using in-memory noop audio/VAD/STT/keyboard adapters.

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, RwLock};

use mech_comm_application::dto::AppConfig;
use mech_comm_application::ports::NoopRiskySettingsExecutor;
use mech_comm_application::ports::{
    AudioCapture, Clock, CommandAnalyzer, ConfigRepository, GatedCommandAnalyzer,
    IdentityProfileComposition, KeyboardController, MemoryConfigRepository, ProfileRepository,
    SttEngine, SystemClock, SystemCommandEffects, VoiceActivityDetector,
};
use mech_comm_application::use_cases::{
    ExecuteCommandOptions, ExecuteCommandUseCase, LoadProfileUseCase, ProfileBuffers,
    SettingsUseCase, StartListeningUseCase, StopListeningUseCase,
};
use mech_comm_domain::{
    AppResult, AudioCaptureMetrics, AudioChunk, AudioDevice, CommandNode, CommandSchema,
    RecognitionResult, RecognizedCommand, VadResult,
};

use mech_comm_presentation_core::app_view_state::{ApplyJob, SharedViewState};
use mech_comm_presentation_core::controller::{
    spawn_event_processor, ChannelEventSink, UiController, UiDependencies,
};
use mech_comm_presentation_core::desktop_system_command_effects::DesktopSystemCommandEffects;

#[derive(Default)]
struct NoopAudio {
    listening: bool,
}

impl AudioCapture for NoopAudio {
    fn start(&mut self, _on_audio: Box<dyn FnMut(AudioChunk) + Send + 'static>) -> AppResult<()> {
        self.listening = true;
        Ok(())
    }
    fn stop(&mut self) -> AppResult<()> {
        self.listening = false;
        Ok(())
    }
    fn set_device(&mut self, _device: Option<u32>) -> AppResult<()> {
        Ok(())
    }
    fn list_devices(&self) -> AppResult<Vec<AudioDevice>> {
        Ok(vec![AudioDevice {
            id: "noop-mic".into(),
            name: "Noop Microphone (demo)".into(),
            is_default: true,
        }])
    }
    fn is_listening(&self) -> bool {
        self.listening
    }
    fn metrics(&self) -> AudioCaptureMetrics {
        AudioCaptureMetrics::default()
    }
    fn active_input_label(&self) -> String {
        "noop audio (demo)".into()
    }
}

struct NoopVad;
impl VoiceActivityDetector for NoopVad {
    fn process_chunk(&mut self, _chunk: &AudioChunk) -> Vec<VadResult> {
        Vec::new()
    }
    fn reset(&mut self) {}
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
}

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
    fn analyze(&self, _words: &[String]) -> Vec<RecognizedCommand> {
        vec![]
    }
}

struct NoopProfileRepo;
impl ProfileRepository for NoopProfileRepo {
    fn load_profile(&self, _name: &str) -> AppResult<Vec<CommandSchema>> {
        Ok(vec![])
    }
    fn list_profiles(&self) -> AppResult<Vec<String>> {
        Ok(vec!["demo-profile".into()])
    }
    fn save_profile(&self, _name: &str, _schemas: &[CommandSchema]) -> AppResult<()> {
        Ok(())
    }
}

fn main() {
    let (rx, sink) = ChannelEventSink::create();

    let audio: Arc<Mutex<dyn AudioCapture>> = Arc::new(Mutex::new(NoopAudio::default()));
    let vad: Arc<Mutex<Box<dyn VoiceActivityDetector>>> = Arc::new(Mutex::new(Box::new(NoopVad)));
    let stt: Arc<Mutex<Box<dyn SttEngine>>> = Arc::new(Mutex::new(Box::new(NoopStt)));
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);

    let start_uc = Arc::new(StartListeningUseCase::new(
        audio.clone(),
        vad.clone(),
        stt.clone(),
        sink.clone(),
        clock,
    ));
    let stop_uc = Arc::new(StopListeningUseCase::new(
        audio.clone(),
        stt.clone(),
        sink.clone(),
    ));
    let view_state = Arc::new(SharedViewState::default());
    let voice_input_enabled = Arc::new(AtomicBool::new(true));
    let system_effects: Arc<dyn SystemCommandEffects> = Arc::new(DesktopSystemCommandEffects {
        voice_input_enabled: voice_input_enabled.clone(),
        stop_listening: stop_uc.clone(),
        view_state: view_state.clone(),
    });
    let schemas = Arc::new(RwLock::new(vec![]));
    let command_nodes = Arc::new(RwLock::new(Vec::<CommandNode>::new()));
    let analyzer: Arc<dyn CommandAnalyzer> = Arc::new(GatedCommandAnalyzer::new(
        Arc::new(NoopAnalyzer),
        AppConfig::default().command_analyzer.execution_gate,
    ));
    let execute_uc = Arc::new(ExecuteCommandUseCase::new(
        Arc::new(NoopKeyboard),
        analyzer,
        sink.clone(),
        schemas.clone(),
        ExecuteCommandOptions::new(AppConfig::default().command_analyzer.min_confidence),
        voice_input_enabled.clone(),
        system_effects,
    ));

    spawn_event_processor(rx, view_state.clone(), execute_uc.clone());
    let profile_buffers = ProfileBuffers {
        schemas: schemas.clone(),
        command_nodes: command_nodes.clone(),
    };
    let profile_repo: Arc<dyn ProfileRepository> = Arc::new(NoopProfileRepo);
    let load_profile_uc = Arc::new(LoadProfileUseCase::new(
        profile_repo,
        Arc::new(IdentityProfileComposition),
        profile_buffers,
        stt.clone(),
    ));

    let mut demo_config = AppConfig::default();
    demo_config.ui.first_run_completed = true;
    let repo = Arc::new(MemoryConfigRepository::new(demo_config.clone()));
    let initial = repo.load().unwrap_or(demo_config);
    let settings = Arc::new(SettingsUseCase::new(
        repo,
        Arc::new(NoopRiskySettingsExecutor),
        initial,
    ));
    let apply_job = ApplyJob::new();

    let controller = Arc::new(UiController::new(UiDependencies {
        start_uc,
        stop_uc,
        execute_uc,
        event_sink: sink,
        audio,
        load_profile_uc,
        view_state,
        voice_input_enabled,
        settings,
        apply_job,
        model_downloader: None,
    }));

    mech_comm_presentation_tauri::run(controller);
}
