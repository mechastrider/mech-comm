//! Infrastructure layer: adapters for audio, STT, VAD, keyboard, config.

pub mod audio;
pub mod command;
pub mod config;
pub mod download;
pub mod keyboard;
pub mod locale;
#[cfg(any(feature = "sherpa", feature = "vosk", feature = "whisper"))]
pub mod stt;
pub mod vad;

#[cfg(test)]
mod tests {}
pub mod dialogue;
