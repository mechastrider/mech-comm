use std::panic;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, RwLock};

use clap::Parser;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::EnvFilter;

use mech_comm_application::dto::AppConfig;
use mech_comm_application::ports::{
    AudioCapture, Clock, CommandAnalyzer, KeyboardController, PresetRepository, SttEngine,
    SystemClock, SystemCommandEffects, VoiceActivityDetector,
};
use mech_comm_application::use_cases::{
    ExecuteCommandUseCase, StartListeningUseCase, StopListeningUseCase,
};
use mech_comm_domain::{
    AppResult, AudioCaptureMetrics, AudioChunk, AudioDevice, CommandNode, CommandSchema,
    RecognitionResult, RecognizedCommand, VadResult,
};
use mech_comm_presentation_desktop::app::MechCommApp;
use mech_comm_presentation_desktop::app_view_state::SharedViewState;
use mech_comm_presentation_desktop::controller::{
    spawn_event_processor, ChannelEventSink, PresetBuffers, UiController,
};
use mech_comm_presentation_desktop::desktop_system_command_effects::DesktopSystemCommandEffects;

#[derive(Parser)]
#[command(name = "mech-comm", version, about = "Voice-controlled game input")]
struct Cli {
    #[arg(long, default_value = "config.yaml")]
    config: String,

    #[arg(long)]
    log_level: Option<String>,

    #[arg(long, help = "Use fake adapters (no audio/VAD/STT/keyboard)")]
    fake: bool,
}

fn main() {
    let cli = Cli::parse();
    init_telemetry(&cli.log_level);

    let config = load_config(&cli.config);

    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        config_path = %cli.config,
        fake = cli.fake,
        stt_model = %config.stt.model_path,
        "mech-comm bootstrap starting"
    );

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([900.0, 600.0])
            .with_min_inner_size([600.0, 400.0]),
        ..Default::default()
    };

    if cli.fake {
        run_with_fake(&options);
    } else {
        run_with_real(&options, &config);
    }
}

fn run_with_fake(options: &eframe::NativeOptions) {
    let (rx, sink) = ChannelEventSink::create();

    let audio: Arc<Mutex<dyn AudioCapture>> = Arc::new(Mutex::new(FakeAudio));
    let vad: Arc<Mutex<dyn VoiceActivityDetector>> = Arc::new(Mutex::new(FakeVad));
    let stt: Arc<Mutex<dyn SttEngine>> = Arc::new(Mutex::new(FakeStt));
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);

    let start_uc = Arc::new(StartListeningUseCase::new(
        audio.clone(),
        vad,
        stt.clone(),
        sink.clone(),
        clock,
    ));
    let stop_uc = Arc::new(StopListeningUseCase::new(audio.clone(), stt));
    let schemas = Arc::new(RwLock::new(Vec::<CommandSchema>::new()));
    let command_nodes = Arc::new(RwLock::new(Vec::<CommandNode>::new()));
    let view_state = Arc::new(SharedViewState::default());
    let voice_input_enabled = Arc::new(AtomicBool::new(true));
    let system_effects: Arc<dyn SystemCommandEffects> = Arc::new(DesktopSystemCommandEffects {
        voice_input_enabled: voice_input_enabled.clone(),
        stop_listening: stop_uc.clone(),
        view_state: view_state.clone(),
    });
    let execute_uc = Arc::new(ExecuteCommandUseCase::new(
        Arc::new(mech_comm_infrastructure::keyboard::NoopKeyboardController),
        Arc::new(FakeAnalyzer),
        sink,
        schemas.clone(),
        0.5,
        voice_input_enabled.clone(),
        system_effects,
    ));

    spawn_event_processor(rx, view_state.clone(), execute_uc.clone());

    let preset_buffers = PresetBuffers {
        schemas,
        command_nodes,
    };
    let controller = Arc::new(UiController::new(
        start_uc,
        stop_uc,
        execute_uc,
        audio,
        Arc::new(FakePresetRepo),
        preset_buffers,
        view_state,
        voice_input_enabled,
    ));

    launch_gui(options, controller);
}

fn run_with_real(options: &eframe::NativeOptions, config: &AppConfig) {
    let (rx, sink) = ChannelEventSink::create();

    let audio: Arc<Mutex<dyn AudioCapture>> = Arc::new(Mutex::new(
        mech_comm_infrastructure::audio::CpalAudioCapture::new(),
    ));

    let vad: Arc<Mutex<dyn VoiceActivityDetector>> = {
        match mech_comm_infrastructure::vad::SileroVad::new(&config.vad) {
            Ok(v) => Arc::new(Mutex::new(v)),
            Err(e) => {
                tracing::warn!(error = %e, "VAD init failed, falling back to fake");
                Arc::new(Mutex::new(FakeVad))
            }
        }
    };

    let stt: Arc<Mutex<dyn SttEngine>> = create_stt_engine(&config.stt);
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);

    let keyboard: Arc<dyn KeyboardController> =
        Arc::new(mech_comm_infrastructure::keyboard::NoopKeyboardController);
    let preset_repo: Arc<dyn PresetRepository> =
        Arc::new(mech_comm_infrastructure::command::JsonPresetRepository::with_default_dir());
    let schemas = Arc::new(RwLock::new(Vec::<CommandSchema>::new()));
    let command_nodes = Arc::new(RwLock::new(Vec::<CommandNode>::new()));
    let analyzer: Arc<dyn CommandAnalyzer> = Arc::new(
        mech_comm_infrastructure::command::PhoneticCommandAnalyzer::new(
            Arc::clone(&schemas),
            Arc::clone(&command_nodes),
            Box::new(mech_comm_infrastructure::command::RussianPhoneticEncoder),
            0.5,
        ),
    );

    let start_uc = Arc::new(StartListeningUseCase::new(
        audio.clone(),
        vad,
        stt.clone(),
        sink.clone(),
        clock,
    ));
    let stop_uc = Arc::new(StopListeningUseCase::new(audio.clone(), stt));
    let view_state = Arc::new(SharedViewState::default());
    let voice_input_enabled = Arc::new(AtomicBool::new(true));
    let system_effects: Arc<dyn SystemCommandEffects> = Arc::new(DesktopSystemCommandEffects {
        voice_input_enabled: voice_input_enabled.clone(),
        stop_listening: stop_uc.clone(),
        view_state: view_state.clone(),
    });
    let execute_uc = Arc::new(ExecuteCommandUseCase::new(
        keyboard,
        analyzer,
        sink,
        schemas.clone(),
        0.5,
        voice_input_enabled.clone(),
        system_effects,
    ));

    spawn_event_processor(rx, view_state.clone(), execute_uc.clone());

    let preset_buffers = PresetBuffers {
        schemas,
        command_nodes,
    };
    let controller = Arc::new(UiController::new(
        start_uc,
        stop_uc,
        execute_uc,
        audio,
        preset_repo,
        preset_buffers,
        view_state,
        voice_input_enabled,
    ));

    launch_gui(options, controller);
}

#[cfg(feature = "vosk")]
fn create_stt_engine(config: &mech_comm_application::dto::SttConfig) -> Arc<Mutex<dyn SttEngine>> {
    match mech_comm_infrastructure::stt::VoskSttEngine::new(config) {
        Ok(engine) => Arc::new(Mutex::new(engine)),
        Err(e) => {
            tracing::warn!(error = %e, "Vosk STT init failed, falling back to fake");
            Arc::new(Mutex::new(FakeStt))
        }
    }
}

#[cfg(not(feature = "vosk"))]
fn create_stt_engine(_config: &mech_comm_application::dto::SttConfig) -> Arc<Mutex<dyn SttEngine>> {
    tracing::warn!("Vosk feature not enabled, using fake STT");
    Arc::new(Mutex::new(FakeStt))
}

fn load_config(path: &str) -> AppConfig {
    match std::fs::read_to_string(path) {
        Ok(contents) => match serde_yaml::from_str(&contents) {
            Ok(config) => {
                tracing::info!(path, "config loaded");
                config
            }
            Err(e) => {
                tracing::warn!(path, error = %e, "config parse failed, using defaults");
                AppConfig::default()
            }
        },
        Err(e) => {
            tracing::warn!(path, error = %e, "config file not found, using defaults");
            AppConfig::default()
        }
    }
}

fn launch_gui(_options: &eframe::NativeOptions, controller: Arc<UiController>) {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([900.0, 600.0])
            .with_min_inner_size([600.0, 400.0]),
        ..Default::default()
    };

    if let Err(e) = eframe::run_native(
        "Mech-Comm",
        options,
        Box::new(move |_cc| Ok(Box::new(MechCommApp::new(controller)))),
    ) {
        tracing::error!(error = %e, "eframe exited with error");
    }
}

fn init_telemetry(log_level: &Option<String>) {
    let env_filter = match log_level.as_deref() {
        Some(lvl) => EnvFilter::try_new(lvl).unwrap_or_else(|e| {
            eprintln!("invalid --log-level: {e}; falling back to info");
            EnvFilter::try_new("info").unwrap()
        }),
        None => EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| EnvFilter::try_new("info").unwrap()),
    };

    let file_appender = tracing_appender::rolling::daily("var/log", "mech-comm.log");
    let (file_writer, _guard) = tracing_appender::non_blocking(file_appender);

    let fmt_layer = tracing_subscriber::fmt::layer().with_writer(std::io::stdout);
    let file_layer = tracing_subscriber::fmt::layer().with_writer(file_writer);

    tracing_subscriber::registry()
        .with(env_filter)
        .with(fmt_layer)
        .with(file_layer)
        .init();

    panic::set_hook(Box::new(|info| {
        let backtrace = std::backtrace::Backtrace::capture();
        tracing::error!(
            panic_message = %info,
            backtrace = %backtrace,
            "thread panicked"
        );
    }));
}

struct FakeAudio;

impl AudioCapture for FakeAudio {
    fn start(&mut self, _on_audio: Box<dyn FnMut(AudioChunk) + Send + 'static>) -> AppResult<()> {
        Ok(())
    }
    fn stop(&mut self) -> AppResult<()> {
        Ok(())
    }
    fn set_device(&mut self, _device: Option<u32>) -> AppResult<()> {
        Ok(())
    }
    fn list_devices(&self) -> AppResult<Vec<AudioDevice>> {
        Ok(vec![])
    }
    fn is_listening(&self) -> bool {
        false
    }
    fn metrics(&self) -> AudioCaptureMetrics {
        AudioCaptureMetrics::default()
    }
}

struct FakeVad;

impl VoiceActivityDetector for FakeVad {
    fn process_chunk(&mut self, _chunk: &AudioChunk) -> Vec<VadResult> {
        Vec::new()
    }
    fn reset(&mut self) {}
}

struct FakeStt;

impl SttEngine for FakeStt {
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

struct FakeAnalyzer;

impl CommandAnalyzer for FakeAnalyzer {
    fn analyze(&self, _words: &[String]) -> Vec<RecognizedCommand> {
        vec![]
    }
}

struct FakePresetRepo;

impl PresetRepository for FakePresetRepo {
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
