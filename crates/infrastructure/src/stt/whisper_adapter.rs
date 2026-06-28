use std::path::Path;
use std::sync::{Arc, Mutex};

use mech_comm_application::dto::SttConfig;
use mech_comm_application::ports::SttEngine;
use mech_comm_domain::{AppError, AppResult, AudioChunk, RecognitionResult};
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

const TARGET_SAMPLE_RATE: u32 = 16000;
const DEFAULT_THREADS: i32 = 2;

type ResultCallback = Arc<Mutex<Box<dyn FnMut(RecognitionResult) + Send>>>;

pub struct WhisperSttEngine {
    model_path: String,
    language: String,
    initial_prompt: Option<String>,
    on_result: Option<ResultCallback>,
    streaming: bool,
    utterance_audio: Vec<f32>,
    utterance_start_ms: u64,
    last_audio_timestamp_ms: u64,
    utterance_id: Option<u64>,
}

impl WhisperSttEngine {
    pub fn new(config: &SttConfig) -> AppResult<Self> {
        let model_path = config.model_path.trim().to_string();
        if model_path.is_empty() {
            return Err(AppError::Stt {
                msg: "Whisper model path is empty (use stt.model_path)".into(),
            });
        }
        if !Path::new(&model_path).exists() {
            return Err(AppError::Stt {
                msg: format!("Whisper model file not found: {model_path}"),
            });
        }

        Ok(Self {
            model_path,
            language: config.language.trim().to_string(),
            initial_prompt: None,
            on_result: None,
            streaming: false,
            utterance_audio: Vec::new(),
            utterance_start_ms: 0,
            last_audio_timestamp_ms: 0,
            utterance_id: None,
        })
    }

    fn validate_chunk(chunk: &AudioChunk) -> AppResult<()> {
        if chunk.sample_rate != TARGET_SAMPLE_RATE {
            return Err(AppError::Stt {
                msg: format!(
                    "Whisper STT expects {TARGET_SAMPLE_RATE} Hz audio, got {} Hz",
                    chunk.sample_rate
                ),
            });
        }
        if chunk.channels != 1 {
            return Err(AppError::Stt {
                msg: format!(
                    "Whisper STT expects mono audio, got {} channels",
                    chunk.channels
                ),
            });
        }
        Ok(())
    }

    fn decode_current_utterance(&self) -> AppResult<String> {
        let ctx =
            WhisperContext::new_with_params(&self.model_path, WhisperContextParameters::default())
                .map_err(|e| AppError::Stt {
                    msg: format!("failed to load Whisper model {}: {e}", self.model_path),
                })?;
        let mut state = ctx.create_state().map_err(|e| AppError::Stt {
            msg: format!("failed to create Whisper state: {e}"),
        })?;

        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        params.set_n_threads(DEFAULT_THREADS);
        params.set_no_timestamps(true);
        params.set_print_special(false);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_timestamps(false);
        params.set_translate(false);

        if self.language.is_empty() || self.language.eq_ignore_ascii_case("auto") {
            params.set_detect_language(true);
            params.set_language(None);
        } else {
            params.set_detect_language(false);
            params.set_language(Some(&self.language));
        }

        if let Some(prompt) = self.initial_prompt.as_deref() {
            if !prompt.is_empty() {
                params.set_initial_prompt(prompt);
            }
        }

        state
            .full(params, &self.utterance_audio)
            .map_err(|e| AppError::Stt {
                msg: format!("Whisper decode failed: {e}"),
            })?;

        let text = state
            .as_iter()
            .map(|segment| segment.to_string())
            .collect::<Vec<_>>()
            .join(" ")
            .trim()
            .to_string();
        Ok(text)
    }
}

impl SttEngine for WhisperSttEngine {
    fn start_streaming(
        &mut self,
        on_result: Box<dyn FnMut(RecognitionResult) + Send + 'static>,
    ) -> AppResult<()> {
        if self.streaming {
            return Err(AppError::Stt {
                msg: "already streaming".into(),
            });
        }
        self.on_result = Some(Arc::new(Mutex::new(on_result)));
        self.streaming = true;
        self.utterance_audio.clear();
        self.utterance_start_ms = 0;
        self.last_audio_timestamp_ms = 0;
        tracing::info!(model = %self.model_path, "Whisper STT streaming started");
        Ok(())
    }

    fn set_command_grammar_phrases(&mut self, phrases: Vec<String>) -> AppResult<()> {
        let prompt = phrases
            .into_iter()
            .map(|p| p.trim().to_string())
            .filter(|p| !p.is_empty())
            .take(64)
            .collect::<Vec<_>>()
            .join(", ");
        self.initial_prompt = if prompt.is_empty() {
            None
        } else {
            Some(prompt)
        };
        Ok(())
    }

    fn process_audio(&mut self, chunk: AudioChunk) -> AppResult<()> {
        if !self.streaming {
            return Err(AppError::Stt {
                msg: "not streaming".into(),
            });
        }
        Self::validate_chunk(&chunk)?;
        if self.utterance_start_ms == 0 {
            self.utterance_start_ms = chunk.timestamp_ms;
        }
        self.last_audio_timestamp_ms = chunk.timestamp_ms;
        self.utterance_audio.extend(
            chunk
                .samples
                .into_iter()
                .map(|sample| f32::from(sample) / 32768.0),
        );
        Ok(())
    }

    fn on_utterance_start(&mut self, _prebuffer_chunks: usize) -> AppResult<()> {
        self.utterance_audio.clear();
        self.utterance_start_ms = 0;
        Ok(())
    }

    fn on_utterance_start_traced(
        &mut self,
        utterance_id: u64,
        prebuffer_chunks: usize,
    ) -> AppResult<()> {
        self.utterance_id = Some(utterance_id);
        self.on_utterance_start(prebuffer_chunks)
    }

    fn finalize_utterance(&mut self) -> AppResult<()> {
        if !self.streaming {
            return Ok(());
        }
        if self.utterance_audio.is_empty() {
            self.utterance_start_ms = 0;
            return Ok(());
        }

        let text = self.decode_current_utterance()?;
        if !text.is_empty() {
            if let Some(callback) = &self.on_result {
                let mut cb = callback.lock().map_err(|e| AppError::Stt {
                    msg: format!("Whisper result callback lock poisoned: {e}"),
                })?;
                cb(RecognitionResult {
                    text,
                    is_final: true,
                    utterance_id: self.utterance_id,
                    started_at_ms: self.utterance_start_ms,
                    ended_at_ms: self.last_audio_timestamp_ms,
                    latency_from_end_ms: self
                        .last_audio_timestamp_ms
                        .saturating_sub(self.utterance_start_ms),
                });
            }
        }

        self.utterance_audio.clear();
        self.utterance_start_ms = 0;
        Ok(())
    }

    fn stop_streaming(&mut self) -> AppResult<()> {
        if !self.streaming {
            return Ok(());
        }
        self.finalize_utterance()?;
        self.streaming = false;
        self.on_result = None;
        self.utterance_audio.clear();
        self.utterance_start_ms = 0;
        self.last_audio_timestamp_ms = 0;
        tracing::info!("Whisper STT streaming stopped");
        Ok(())
    }

    fn is_streaming(&self) -> bool {
        self.streaming
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mech_comm_application::dto::SttEngineKind;

    #[test]
    fn new_requires_existing_model_path() {
        let config = SttConfig {
            engine: SttEngineKind::Vosk,
            model_path: "./models/this_file_does_not_exist.bin".into(),
            ..SttConfig::default()
        };
        let err = WhisperSttEngine::new(&config).unwrap_err();
        assert!(matches!(err, AppError::Stt { .. }));
    }
}
