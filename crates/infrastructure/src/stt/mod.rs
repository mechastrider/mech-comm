#[cfg(feature = "sherpa")]
mod sherpa_adapter;
#[cfg(feature = "vosk")]
mod vosk_adapter;

#[cfg(feature = "sherpa")]
pub use sherpa_adapter::{validate_sherpa_model_dir, SherpaSttEngine};
#[cfg(feature = "vosk")]
pub use vosk_adapter::VoskSttEngine;
