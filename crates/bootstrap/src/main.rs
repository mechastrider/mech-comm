#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod dev_diagnostics;
mod risky_executor;
mod runtime_paths;

use std::panic;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, RwLock};

use clap::Parser;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::EnvFilter;

use mech_comm_application::dto::{AppConfig, LanguageHandle, PipelineEvent, SttEngineKind};
use mech_comm_application::ports::NoopRiskySettingsExecutor;
use mech_comm_application::ports::{
    AudioCapture, Clock, CommandAnalyzer, ConfigRepository, GatedCommandAnalyzer,
    KeyboardController, ProfileRepository, RuntimeDiagnostics, SttEngine, SystemClock,
    SystemCommandEffects, VoiceActivityDetector,
};
use mech_comm_application::use_cases::{
    ExecuteCommandOptions, ExecuteCommandUseCase, LoadProfileUseCase, ProfileBuffers,
    SettingsUseCase, StartListeningUseCase, StopListeningUseCase,
};
use mech_comm_domain::{
    AppResult, AudioCaptureMetrics, AudioChunk, AudioDevice, CommandNode, CommandSchema,
    RecognitionResult, RecognizedCommand, VadResult,
};
use mech_comm_infrastructure::command::InfrastructureProfileComposition;
use mech_comm_infrastructure::config::{MemoryConfigRepository, YamlConfigRepository};
use mech_comm_presentation_core::app_view_state::{ApplyJob, SharedViewState};
use mech_comm_presentation_core::controller::{
    spawn_event_processor_with_diagnostics, ChannelEventSink, UiController, UiDependencies,
};
use mech_comm_presentation_core::desktop_system_command_effects::DesktopSystemCommandEffects;

#[derive(Parser)]
#[command(name = "mech-comm", version, about = "Voice-controlled game input")]
struct Cli {
    #[arg(long)]
    config: Option<PathBuf>,

    #[arg(long)]
    log_level: Option<String>,

    #[arg(long, help = "Use fake adapters (no audio/VAD/STT/keyboard)")]
    fake: bool,
}

fn main() {
    let cli = Cli::parse();
    let runtime_paths = runtime_paths::prepare(cli.config.as_deref()).unwrap_or_else(|e| {
        eprintln!("mech-comm startup failed: {e}");
        std::process::exit(2);
    });
    let _log_guard = init_telemetry(&cli.log_level);

    let repo: Arc<dyn ConfigRepository> = if cli.fake {
        let mut fake_config = AppConfig::default();
        fake_config.ui.first_run_completed = true;
        Arc::new(MemoryConfigRepository::new(fake_config))
    } else {
        Arc::new(YamlConfigRepository::new(Some(
            runtime_paths.config_path.clone(),
        )))
    };

    let mut initial = repo.load().unwrap_or_else(|e| {
        tracing::warn!(error = %e, "config load failed, using defaults");
        AppConfig::default()
    });

    if !initial.ui.first_run_completed {
        initial.language = mech_comm_infrastructure::locale::detect_system_language();
        tracing::info!(
            language = initial.language.code(),
            "fresh install: language detected from OS locale"
        );
    }

    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        config_path = %runtime_paths.config_path.display(),
        working_dir = %runtime_paths.working_dir.display(),
        fake = cli.fake,
        stt_engine = ?initial.stt.engine,
        stt_model = %initial.stt.model_path,
        sherpa_model_dir = %initial.stt.sherpa.model_dir,
        "mech-comm bootstrap starting"
    );

    let relay = Arc::new(mech_comm_infrastructure::dialogue::LocalConnection(
        runtime_paths.config_path.with_file_name("comm-relay.json"),
    ));
    if cli.fake {
        run_with_fake(repo, initial, relay);
    } else {
        run_with_real(repo, initial, relay);
    }
}

fn run_with_fake(
    repo: Arc<dyn ConfigRepository>,
    initial: AppConfig,
    relay: Arc<dyn mech_comm_application::dialogue::Connection>,
) {
    let diagnostics_runtime = dev_diagnostics::start(&initial);
    let diagnostics = diagnostics_runtime.handle();
    let (rx, sink) = ChannelEventSink::create_with_diagnostics(diagnostics.clone());
    let sink: Arc<dyn mech_comm_application::ports::EventSink> = sink;

    let audio: Arc<Mutex<dyn AudioCapture>> = Arc::new(Mutex::new(FakeAudio::default()));
    let vad: Arc<Mutex<Box<dyn VoiceActivityDetector>>> = Arc::new(Mutex::new(Box::new(FakeVad)));
    let raw_stt: Box<dyn SttEngine> = Box::new(FakeStt);
    let stt_wrapped = diagnostics_runtime.wrap_stt(raw_stt);
    let stt: Arc<Mutex<Box<dyn SttEngine>>> = Arc::new(Mutex::new(stt_wrapped));
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);

    let start_uc = Arc::new(
        StartListeningUseCase::new(audio.clone(), vad, stt.clone(), sink.clone(), clock)
            .with_diagnostics(diagnostics.clone()),
    );
    let stop_uc = Arc::new(StopListeningUseCase::new(
        audio.clone(),
        stt.clone(),
        sink.clone(),
    ));
    let schemas = Arc::new(RwLock::new(Vec::<CommandSchema>::new()));
    let command_nodes = Arc::new(RwLock::new(Vec::<CommandNode>::new()));
    let view_state = Arc::new(SharedViewState::default());
    let voice_input_enabled = Arc::new(AtomicBool::new(true));
    let system_effects: Arc<dyn SystemCommandEffects> = Arc::new(DesktopSystemCommandEffects {
        voice_input_enabled: voice_input_enabled.clone(),
        stop_listening: stop_uc.clone(),
        view_state: view_state.clone(),
    });
    let analyzer: Arc<dyn CommandAnalyzer> = Arc::new(GatedCommandAnalyzer::new(
        Arc::new(FakeAnalyzer),
        initial.command_analyzer.execution_gate,
    ));
    let execute_uc = Arc::new(
        ExecuteCommandUseCase::new(
            Arc::new(mech_comm_infrastructure::keyboard::NoopKeyboardController),
            analyzer,
            sink.clone(),
            schemas.clone(),
            ExecuteCommandOptions::new(initial.command_analyzer.min_confidence),
            voice_input_enabled.clone(),
            system_effects,
        )
        .with_dialogue(
            relay,
            Box::<mech_comm_infrastructure::dialogue::VoiceNameMatcher>::default(),
        )
        .with_diagnostics(diagnostics.clone()),
    );

    spawn_event_processor_with_diagnostics(rx, view_state.clone(), execute_uc.clone(), diagnostics);

    let profile_buffers = ProfileBuffers {
        schemas,
        command_nodes,
    };
    let profile_repo: Arc<dyn ProfileRepository> = Arc::new(FakeProfileRepo);
    let load_profile_uc = Arc::new(LoadProfileUseCase::new(
        profile_repo,
        Arc::new(InfrastructureProfileComposition::default()),
        profile_buffers,
        stt.clone(),
    ));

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

fn run_with_real(
    repo: Arc<dyn ConfigRepository>,
    initial: AppConfig,
    relay: Arc<dyn mech_comm_application::dialogue::Connection>,
) {
    let diagnostics_runtime = dev_diagnostics::start(&initial);
    let diagnostics = diagnostics_runtime.handle();
    let (rx, sink) = ChannelEventSink::create_with_diagnostics(diagnostics.clone());
    let sink: Arc<dyn mech_comm_application::ports::EventSink> = sink;

    let audio: Arc<Mutex<dyn AudioCapture>> = Arc::new(Mutex::new(
        mech_comm_infrastructure::audio::CpalAudioCapture::new_with_diagnostics(
            diagnostics.clone(),
        ),
    ));

    let vad: Arc<Mutex<Box<dyn VoiceActivityDetector>>> = {
        match mech_comm_infrastructure::vad::SileroVad::new(&initial.vad) {
            Ok(v) => Arc::new(Mutex::new(Box::new(v))),
            Err(e) => {
                tracing::warn!(error = %e, "VAD init failed, falling back to fake");
                Arc::new(Mutex::new(Box::new(FakeVad)))
            }
        }
    };

    let raw_stt = create_stt_engine_or_fake(&initial.stt, sink.as_ref(), diagnostics.clone());
    let stt_wrapped = diagnostics_runtime.wrap_stt(raw_stt);
    let stt: Arc<Mutex<Box<dyn SttEngine>>> = Arc::new(Mutex::new(stt_wrapped));
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);

    #[cfg(target_os = "windows")]
    let keyboard: Arc<dyn KeyboardController> = {
        let profile =
            mech_comm_infrastructure::keyboard::KeyboardProfile::from_config(&initial.keyboard);
        Arc::new(
            mech_comm_infrastructure::keyboard::WindowsSendInputKeyboard::from_profile(&profile),
        )
    };
    #[cfg(not(target_os = "windows"))]
    let keyboard: Arc<dyn KeyboardController> =
        Arc::new(mech_comm_infrastructure::keyboard::NoopKeyboardController);
    let language = LanguageHandle::new(initial.command_language());
    let profile_repo: Arc<dyn ProfileRepository> = Arc::new(
        mech_comm_infrastructure::command::JsonProfileRepository::with_default_dir_and_language(
            language.clone(),
        ),
    );
    let schemas = Arc::new(RwLock::new(Vec::<CommandSchema>::new()));
    let command_nodes = Arc::new(RwLock::new(Vec::<CommandNode>::new()));
    let analyzer: Arc<dyn CommandAnalyzer> = Arc::new(GatedCommandAnalyzer::new(
        mech_comm_infrastructure::command::create_command_analyzer(
            Arc::clone(&command_nodes),
            &initial.command_analyzer,
            initial.command_analyzer.min_confidence,
            language.clone(),
        ),
        initial.command_analyzer.execution_gate,
    ));

    let start_uc = Arc::new(
        StartListeningUseCase::new(audio.clone(), vad.clone(), stt.clone(), sink.clone(), clock)
            .with_diagnostics(diagnostics.clone()),
    );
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
    let execute_uc = Arc::new(
        ExecuteCommandUseCase::new(
            keyboard,
            analyzer,
            sink.clone(),
            schemas.clone(),
            ExecuteCommandOptions::new(initial.command_analyzer.min_confidence),
            voice_input_enabled.clone(),
            system_effects,
        )
        .with_dialogue(
            relay,
            Box::<mech_comm_infrastructure::dialogue::VoiceNameMatcher>::default(),
        )
        .with_diagnostics(diagnostics.clone()),
    );

    spawn_event_processor_with_diagnostics(rx, view_state.clone(), execute_uc.clone(), diagnostics);

    let profile_buffers = ProfileBuffers {
        schemas,
        command_nodes,
    };
    let load_profile_uc = Arc::new(LoadProfileUseCase::new(
        profile_repo.clone(),
        Arc::new(InfrastructureProfileComposition::with_language(
            language.clone(),
        )),
        profile_buffers,
        stt.clone(),
    ));

    let risky: Arc<dyn mech_comm_application::ports::RiskySettingsExecutor> =
        Arc::new(risky_executor::BootstrapRiskyExecutor {
            stt: stt.clone(),
            vad,
            language: language.clone(),
        });
    let settings = Arc::new(SettingsUseCase::new(repo, risky, initial));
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
        model_downloader: Some(Arc::new(
            mech_comm_infrastructure::download::HttpModelDownloader,
        )),
    }));

    mech_comm_presentation_tauri::run(controller);
}

fn create_stt_engine_or_fake(
    config: &mech_comm_application::dto::SttConfig,
    sink: &dyn mech_comm_application::ports::EventSink,
    diagnostics: Arc<dyn RuntimeDiagnostics>,
) -> Box<dyn SttEngine> {
    match create_stt_engine(config, diagnostics) {
        Ok(engine) => engine,
        Err(e) => {
            let context = format!("{:?} STT init failed; using fake STT: {e}", config.engine);
            tracing::error!(error = %e, engine = ?config.engine, "STT init failed, using fake STT");
            sink.emit(PipelineEvent::Error {
                source: "stt".into(),
                context,
            });
            Box::new(FakeStt)
        }
    }
}

fn create_stt_engine(
    config: &mech_comm_application::dto::SttConfig,
    diagnostics: Arc<dyn RuntimeDiagnostics>,
) -> AppResult<Box<dyn SttEngine>> {
    match config.engine {
        SttEngineKind::Vosk => create_vosk_stt_engine(config),
        SttEngineKind::Sherpa => create_sherpa_stt_engine(config, diagnostics),
    }
}

#[cfg(feature = "vosk")]
fn create_vosk_stt_engine(
    config: &mech_comm_application::dto::SttConfig,
) -> AppResult<Box<dyn SttEngine>> {
    Ok(Box::new(mech_comm_infrastructure::stt::VoskSttEngine::new(
        config,
    )?))
}

#[cfg(not(feature = "vosk"))]
fn create_vosk_stt_engine(
    _config: &mech_comm_application::dto::SttConfig,
) -> AppResult<Box<dyn SttEngine>> {
    Err(mech_comm_domain::AppError::Stt {
        msg: "binary was built without Cargo feature `vosk`; rebuild with `--features vosk`".into(),
    })
}

#[cfg(feature = "sherpa")]
fn create_sherpa_stt_engine(
    config: &mech_comm_application::dto::SttConfig,
    diagnostics: Arc<dyn RuntimeDiagnostics>,
) -> AppResult<Box<dyn SttEngine>> {
    Ok(Box::new(
        mech_comm_infrastructure::stt::SherpaSttEngine::new_with_diagnostics(config, diagnostics)?,
    ))
}

#[cfg(not(feature = "sherpa"))]
fn create_sherpa_stt_engine(
    _config: &mech_comm_application::dto::SttConfig,
    _diagnostics: Arc<dyn RuntimeDiagnostics>,
) -> AppResult<Box<dyn SttEngine>> {
    Err(mech_comm_domain::AppError::Stt {
        msg: "binary was built without Cargo feature `sherpa`; rebuild with `--features sherpa`"
            .into(),
    })
}

fn init_telemetry(log_level: &Option<String>) -> tracing_appender::non_blocking::WorkerGuard {
    let env_filter = match log_level.as_deref() {
        Some(lvl) => EnvFilter::try_new(lvl).unwrap_or_else(|e| {
            eprintln!("invalid --log-level: {e}; falling back to info");
            EnvFilter::try_new("info").unwrap()
        }),
        None => EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| EnvFilter::try_new("info").unwrap()),
    };

    // `mech-comm.YYYY-MM-DD.log` — `.log` suffix so Windows Notepad associates correctly.
    let file_appender = tracing_appender::rolling::RollingFileAppender::builder()
        .rotation(tracing_appender::rolling::Rotation::DAILY)
        .filename_prefix("mech-comm")
        .filename_suffix("log")
        .build("var/log")
        .expect("failed to initialize rolling file appender");
    let (file_writer, guard) = tracing_appender::non_blocking(file_appender);

    let fmt_layer = tracing_subscriber::fmt::layer().with_writer(std::io::stdout);
    #[cfg(windows)]
    let file_layer = tracing_subscriber::fmt::layer().with_writer(CrlfMakeWriter(file_writer));
    #[cfg(not(windows))]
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
    guard
}

/// Converts LF → CRLF for Windows Notepad while preserving byte-count semantics of `Write`.
#[cfg(windows)]
#[derive(Clone)]
struct CrlfMakeWriter(tracing_appender::non_blocking::NonBlocking);

#[cfg(windows)]
impl std::io::Write for CrlfMakeWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let mut out = Vec::with_capacity(buf.len().saturating_mul(2));
        for (i, &b) in buf.iter().enumerate() {
            if b == b'\n' && (i == 0 || buf[i - 1] != b'\r') {
                out.push(b'\r');
            }
            out.push(b);
        }
        self.0.write_all(&out)?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.0.flush()
    }
}

#[cfg(windows)]
impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for CrlfMakeWriter {
    type Writer = Self;

    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

#[derive(Default)]
struct FakeAudio {
    listening: bool,
}

impl AudioCapture for FakeAudio {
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
        "fake audio".into()
    }
}

struct FakeVad;

impl VoiceActivityDetector for FakeVad {
    fn process_chunk(&mut self, _chunk: &AudioChunk) -> Vec<VadResult> {
        Vec::new()
    }
    fn reset(&mut self) {}
}

pub(crate) struct FakeStt;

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

struct FakeProfileRepo;

impl ProfileRepository for FakeProfileRepo {
    fn load_profile(&self, _name: &str) -> AppResult<Vec<CommandSchema>> {
        Ok(vec![])
    }
    fn list_profiles(&self) -> AppResult<Vec<String>> {
        Ok(vec![])
    }
    fn save_profile(&self, _name: &str, _schemas: &[CommandSchema]) -> AppResult<()> {
        Ok(())
    }
}
