#[cfg(feature = "sherpa")]
mod sherpa_adapter;
#[cfg(feature = "vosk")]
mod vosk_adapter;
#[cfg(feature = "whisper")]
mod whisper_adapter;

#[cfg(feature = "sherpa")]
pub use sherpa_adapter::{align_sherpa_config, validate_sherpa_model_dir, SherpaSttEngine};
#[cfg(feature = "vosk")]
pub use vosk_adapter::VoskSttEngine;
#[cfg(feature = "whisper")]
pub use whisper_adapter::WhisperSttEngine;
