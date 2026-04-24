//! Infrastructure layer: adapters for audio, STT, VAD, keyboard, config.

pub mod audio;
pub mod command;
pub mod config;
pub mod keyboard;
#[cfg(feature = "vosk")]
pub mod stt;
pub mod vad;

#[cfg(test)]
mod tests {}
