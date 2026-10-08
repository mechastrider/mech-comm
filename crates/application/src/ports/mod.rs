pub mod audio_capture;
pub mod clock;
pub mod command_analyzer;
pub mod config_repository;
pub mod event_sink;
pub mod gated_command_analyzer;
pub mod keyboard_controller;
pub mod memory_config_repository;
pub mod model_downloader;
pub mod profile_composition;
pub mod profile_repository;
pub mod risky_settings_executor;
pub mod runtime_diagnostics;
pub mod stt_engine;
pub mod system_command_effects;
pub mod vad;

pub use audio_capture::AudioCapture;
pub use clock::{Clock, SystemClock};
pub use command_analyzer::{CommandAnalysis, CommandAnalyzer};
pub use config_repository::ConfigRepository;
pub use event_sink::EventSink;
pub use gated_command_analyzer::GatedCommandAnalyzer;
pub use keyboard_controller::KeyboardController;
pub use memory_config_repository::MemoryConfigRepository;
pub use model_downloader::{
    ModelDownloadPhase, ModelDownloadProgress, ModelDownloader, ProgressCallback,
};
pub use profile_composition::{IdentityProfileComposition, ProfileComposition};
pub use profile_repository::{ProfileDefinition, ProfileRepository};
pub use risky_settings_executor::{NoopRiskySettingsExecutor, RiskySettingsExecutor};
pub use runtime_diagnostics::{NoopRuntimeDiagnostics, RuntimeDiagnostics};
pub use stt_engine::SttEngine;
pub use system_command_effects::{NoopSystemCommandEffects, SystemCommandEffects};
pub use vad::VoiceActivityDetector;
