use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, RwLock};

use mech_comm_application::dto::AppConfig;
use mech_comm_application::ports::NoopRiskySettingsExecutor;
use mech_comm_application::ports::{
    AudioCapture, Clock, CommandAnalyzer, ConfigRepository, GatedCommandAnalyzer,
    IdentityPresetComposition, KeyboardController, PresetRepository, SttEngine, SystemClock,
    SystemCommandEffects, VoiceActivityDetector,
};
use mech_comm_application::use_cases::{
    ExecuteCommandOptions, ExecuteCommandUseCase, LoadPresetUseCase, PresetBuffers,
    SettingsUseCase, StartListeningUseCase, StopListeningUseCase,
};
use mech_comm_domain::{
    AppResult, AudioCaptureMetrics, AudioChunk, AudioDevice, CommandNode, CommandSchema,
    RecognitionResult, RecognizedCommand, VadResult,
};

use mech_comm_presentation_desktop::app::MechCommApp;
use mech_comm_presentation_desktop::app_view_state::{ApplyJobState, SharedViewState};
use mech_comm_presentation_desktop::controller::{
    spawn_event_processor, ChannelEventSink, UiController,
};

use mech_comm_presentation_desktop::desktop_system_command_effects::DesktopSystemCommandEffects;
use mech_comm_presentation_desktop::window_options::native_options;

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
        Ok(vec![])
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

struct DemoConfigRepository {
    config: AppConfig,
}

impl DemoConfigRepository {
    fn new(config: AppConfig) -> Self {
        Self { config }
    }
}

impl ConfigRepository for DemoConfigRepository {
    fn load(&self) -> AppResult<AppConfig> {
        Ok(self.config.clone())
    }

    fn save(&self, config: &AppConfig) -> AppResult<()> {
        let _ = config;
        Ok(())
    }
}

struct NoopPresetRepo;
impl PresetRepository for NoopPresetRepo {
    fn load_preset(&self, _name: &str) -> AppResult<Vec<CommandSchema>> {
        Ok(vec![])
    }
    fn list_presets(&self) -> AppResult<Vec<String>> {
        Ok(vec![])
    }
    fn save_preset(&self, _name: &str, _schemas: &[CommandSchema]) -> AppResult<()> {
        Ok(())
    }
}

fn main() -> eframe::Result<()> {
    let options = native_options();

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
    let preset_buffers = PresetBuffers {
        schemas: schemas.clone(),
        command_nodes: command_nodes.clone(),
    };
    let preset_repo: Arc<dyn PresetRepository> = Arc::new(NoopPresetRepo);
    let load_preset_uc = Arc::new(LoadPresetUseCase::new(
        preset_repo.clone(),
        Arc::new(IdentityPresetComposition),
        preset_buffers,
        stt.clone(),
    ));

    let mut demo_config = AppConfig::default();
    demo_config.ui.first_run_completed = true;
    let repo: Arc<dyn ConfigRepository> = Arc::new(DemoConfigRepository::new(demo_config.clone()));
    let initial = repo.load().unwrap_or(demo_config);
    let settings = Arc::new(SettingsUseCase::new(
        repo,
        Arc::new(NoopRiskySettingsExecutor),
        initial,
    ));
    let apply_job = Arc::new(Mutex::new(ApplyJobState::Idle));

    let controller = Arc::new(UiController::new(
        start_uc,
        stop_uc,
        execute_uc,
        sink,
        audio,
        preset_repo,
        load_preset_uc,
        view_state,
        voice_input_enabled,
        settings,
        apply_job,
    ));

    eframe::run_native(
        "Mech-Comm (demo)",
        options,
        Box::new(move |_cc| Ok(Box::new(MechCommApp::new(controller)))),
    )
}
