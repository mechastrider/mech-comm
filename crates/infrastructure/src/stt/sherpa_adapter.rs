use std::collections::BTreeSet;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;

use mech_comm_application::dto::model_catalog;
use mech_comm_application::dto::{
    DiagnosticEvent, SherpaConfig, SherpaHotwordsMode, SherpaMode, SttConfig, SttJobPhase,
};
use mech_comm_application::ports::{NoopRuntimeDiagnostics, RuntimeDiagnostics, SttEngine};
use mech_comm_domain::{AppError, AppResult, AudioChunk, RecognitionResult};
use sherpa_onnx::{
    OfflineNemoEncDecCtcModelConfig, OfflineRecognizer, OfflineRecognizerConfig,
    OfflineSenseVoiceModelConfig, OfflineTransducerModelConfig, OnlineRecognizer,
    OnlineRecognizerConfig, OnlineStream,
};

const TARGET_SAMPLE_RATE: u32 = 16000;
/// GigaAM / NeMo exports expect 64-dim mel features (not the sherpa default 80).
const NEMO_GIGAAM_FEATURE_DIM: i32 = 64;

type ResultCallback = Arc<Mutex<Box<dyn FnMut(RecognitionResult) + Send>>>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StreamingTransducerFiles {
    encoder: String,
    decoder: String,
    joiner: String,
    tokens: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfflineSenseVoiceFiles {
    model: String,
    tokens: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfflineNemoCtcFiles {
    model: String,
    tokens: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum SherpaModelFiles {
    StreamingTransducer(StreamingTransducerFiles),
    OfflineTransducer(StreamingTransducerFiles),
    OfflineSenseVoice(OfflineSenseVoiceFiles),
    OfflineNemoCtc(OfflineNemoCtcFiles),
    OfflineNemoTransducer(StreamingTransducerFiles),
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum OfflineModelFiles {
    Transducer(StreamingTransducerFiles),
    SenseVoice(OfflineSenseVoiceFiles),
    NemoCtc(OfflineNemoCtcFiles),
    NemoTransducer(StreamingTransducerFiles),
}

enum SherpaBackend {
    Streaming {
        recognizer: OnlineRecognizer,
        stream: OnlineStream,
        last_partial: String,
    },
    Offline {
        recognizer: Arc<OfflineRecognizer>,
        buffer: Vec<f32>,
    },
}

pub struct SherpaSttEngine {
    config: SherpaConfig,
    files: SherpaModelFiles,
    backend: Option<SherpaBackend>,
    on_result: Option<ResultCallback>,
    hotwords: Option<String>,
    streaming: bool,
    utterance_start_ms: u64,
    last_audio_timestamp_ms: u64,
    utterance_id: Option<u64>,
    diagnostics: Arc<dyn RuntimeDiagnostics>,
}

impl fmt::Debug for SherpaSttEngine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SherpaSttEngine")
            .field("mode", &self.config.mode)
            .field("model_dir", &self.config.model_dir)
            .field("streaming", &self.streaming)
            .finish_non_exhaustive()
    }
}

impl SherpaSttEngine {
    pub fn new(config: &SttConfig) -> AppResult<Self> {
        Self::new_with_diagnostics(config, Arc::new(NoopRuntimeDiagnostics))
    }

    pub fn new_with_diagnostics(
        config: &SttConfig,
        diagnostics: Arc<dyn RuntimeDiagnostics>,
    ) -> AppResult<Self> {
        let mut sherpa = config.sherpa.clone();
        align_sherpa_config(&mut sherpa)?;
        let files = detect_model_files(&sherpa)?;
        Ok(Self {
            config: sherpa,
            files,
            backend: None,
            on_result: None,
            hotwords: None,
            streaming: false,
            utterance_start_ms: 0,
            last_audio_timestamp_ms: 0,
            utterance_id: None,
            diagnostics,
        })
    }

    fn hotwords_for_decode(&self) -> Option<&str> {
        if mode_supports_hotwords(self.config.mode) {
            self.hotwords.as_deref()
        } else {
            None
        }
    }

    fn create_backend(&self) -> AppResult<SherpaBackend> {
        match &self.files {
            SherpaModelFiles::StreamingTransducer(files) => {
                let recognizer = create_online_recognizer(&self.config, files)?;
                let stream = match self.hotwords_for_decode() {
                    Some(hotwords) => recognizer.create_stream_with_hotwords(hotwords),
                    None => recognizer.create_stream(),
                };
                Ok(SherpaBackend::Streaming {
                    recognizer,
                    stream,
                    last_partial: String::new(),
                })
            }
            SherpaModelFiles::OfflineTransducer(files) => Ok(SherpaBackend::Offline {
                recognizer: Arc::new(create_offline_recognizer(
                    &self.config,
                    &OfflineModelFiles::Transducer(files.clone()),
                )?),
                buffer: Vec::new(),
            }),
            SherpaModelFiles::OfflineSenseVoice(files) => Ok(SherpaBackend::Offline {
                recognizer: Arc::new(create_offline_recognizer(
                    &self.config,
                    &OfflineModelFiles::SenseVoice(files.clone()),
                )?),
                buffer: Vec::new(),
            }),
            SherpaModelFiles::OfflineNemoCtc(files) => Ok(SherpaBackend::Offline {
                recognizer: Arc::new(create_offline_recognizer(
                    &self.config,
                    &OfflineModelFiles::NemoCtc(files.clone()),
                )?),
                buffer: Vec::new(),
            }),
            SherpaModelFiles::OfflineNemoTransducer(files) => Ok(SherpaBackend::Offline {
                recognizer: Arc::new(create_offline_recognizer(
                    &self.config,
                    &OfflineModelFiles::NemoTransducer(files.clone()),
                )?),
                buffer: Vec::new(),
            }),
        }
    }

    fn emit_callback(callback: &ResultCallback, result: RecognitionResult) -> AppResult<()> {
        let mut cb = callback.lock().map_err(|e| AppError::Stt {
            msg: format!("Sherpa result callback lock poisoned: {e}"),
        })?;
        cb(result);
        Ok(())
    }

    fn emit_text(&self, text: String, is_final: bool, timestamp_ms: u64) -> AppResult<()> {
        if text.trim().is_empty() {
            return Ok(());
        }
        let Some(callback) = &self.on_result else {
            return Ok(());
        };
        let started_at_ms = self.utterance_start_ms;
        let result = RecognitionResult {
            text,
            is_final,
            utterance_id: self.utterance_id,
            started_at_ms,
            ended_at_ms: timestamp_ms,
            latency_from_end_ms: timestamp_ms.saturating_sub(started_at_ms),
        };
        Self::emit_callback(callback, result)
    }

    fn validate_chunk(chunk: &AudioChunk) -> AppResult<()> {
        if chunk.sample_rate != TARGET_SAMPLE_RATE {
            return Err(AppError::Stt {
                msg: format!(
                    "Sherpa STT expects {TARGET_SAMPLE_RATE} Hz audio, got {} Hz",
                    chunk.sample_rate
                ),
            });
        }
        if chunk.channels != 1 {
            return Err(AppError::Stt {
                msg: format!(
                    "Sherpa STT expects mono audio, got {} channels",
                    chunk.channels
                ),
            });
        }
        Ok(())
    }

    fn chunk_to_f32(chunk: &AudioChunk) -> Vec<f32> {
        chunk
            .samples
            .iter()
            .map(|s| f32::from(*s) / 32768.0)
            .collect()
    }

    fn decode_ready(recognizer: &OnlineRecognizer, stream: &OnlineStream) {
        while recognizer.is_ready(stream) {
            recognizer.decode(stream);
        }
    }
}

impl SttEngine for SherpaSttEngine {
    fn start_streaming(
        &mut self,
        on_result: Box<dyn FnMut(RecognitionResult) + Send + 'static>,
    ) -> AppResult<()> {
        if self.streaming {
            return Err(AppError::Stt {
                msg: "already streaming".into(),
            });
        }

        self.backend = Some(self.create_backend()?);
        self.on_result = Some(Arc::new(Mutex::new(on_result)));
        self.streaming = true;
        self.utterance_start_ms = 0;
        self.last_audio_timestamp_ms = 0;

        tracing::info!(
            mode = ?self.config.mode,
            model_dir = %self.config.model_dir,
            "Sherpa STT streaming started"
        );
        Ok(())
    }

    fn set_command_grammar_phrases(&mut self, phrases: Vec<String>) -> AppResult<()> {
        self.hotwords = build_hotwords(phrases, self.config.hotwords_mode);
        if self.streaming && mode_supports_hotwords(self.config.mode) {
            self.backend = Some(self.create_backend()?);
            self.utterance_start_ms = 0;
            self.last_audio_timestamp_ms = 0;
            tracing::info!("Sherpa STT backend reloaded after hotwords update");
        } else if self.hotwords.is_some() && !mode_supports_hotwords(self.config.mode) {
            tracing::debug!(
                mode = ?self.config.mode,
                "Sherpa hotwords ignored: only transducer modes support contextual biasing"
            );
        }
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

        let samples = Self::chunk_to_f32(&chunk);
        match self.backend.as_mut().ok_or_else(|| AppError::Stt {
            msg: "Sherpa backend not initialized".into(),
        })? {
            SherpaBackend::Streaming {
                recognizer,
                stream,
                last_partial,
            } => {
                stream.accept_waveform(TARGET_SAMPLE_RATE as i32, &samples);
                Self::decode_ready(recognizer, stream);
                if let Some(result) = recognizer.get_result(stream) {
                    if !result.text.is_empty() && result.text != *last_partial {
                        *last_partial = result.text.clone();
                        self.emit_text(result.text, false, chunk.timestamp_ms)?;
                    }
                }
            }
            SherpaBackend::Offline { buffer, .. } => {
                buffer.extend(samples);
            }
        }
        Ok(())
    }

    fn on_utterance_start(&mut self, _prebuffer_chunks: usize) -> AppResult<()> {
        self.utterance_start_ms = 0;
        if let Some(SherpaBackend::Offline { buffer, .. }) = self.backend.as_mut() {
            buffer.clear();
        }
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

        let backend = self.backend.take().ok_or_else(|| AppError::Stt {
            msg: "Sherpa backend not initialized".into(),
        })?;
        match backend {
            SherpaBackend::Streaming {
                recognizer, stream, ..
            } => {
                stream.input_finished();
                Self::decode_ready(&recognizer, &stream);
                if let Some(result) = recognizer.get_result(&stream) {
                    self.emit_text(result.text, true, self.last_audio_timestamp_ms)?;
                }
                self.backend = Some(self.create_backend()?);
                self.utterance_start_ms = 0;
            }
            SherpaBackend::Offline {
                recognizer,
                mut buffer,
            } => {
                if buffer.is_empty() {
                    self.backend = Some(SherpaBackend::Offline { recognizer, buffer });
                    self.utterance_start_ms = 0;
                    return Ok(());
                }
                let samples = std::mem::take(&mut buffer);
                let recognizer_for_thread = recognizer.clone();
                let hotwords = self.hotwords_for_decode().map(str::to_owned);
                let started_at_ms = self.utterance_start_ms;
                let ended_at_ms = self.last_audio_timestamp_ms;
                let utterance_id = self.utterance_id;
                let Some(callback) = self.on_result.clone() else {
                    self.utterance_start_ms = 0;
                    return Ok(());
                };
                let diagnostics = self.diagnostics.clone();
                let submitted = Instant::now();
                diagnostics.try_record(DiagnosticEvent::SttJob {
                    utterance_id,
                    phase: SttJobPhase::Submitted,
                    scheduling_us: None,
                    run_us: None,
                    audio_ms: Some(ended_at_ms.saturating_sub(started_at_ms)),
                    outcome: None,
                });
                thread::Builder::new()
                    .name("sherpa-offline-stt".into())
                    .spawn(move || {
                        let scheduling_us = submitted.elapsed().as_micros() as u64;
                        let run_started = Instant::now();
                        diagnostics.try_record(DiagnosticEvent::SttJob {
                            utterance_id,
                            phase: SttJobPhase::Started,
                            scheduling_us: Some(scheduling_us),
                            run_us: None,
                            audio_ms: None,
                            outcome: None,
                        });
                        match recognize_offline(
                            &recognizer_for_thread,
                            &samples,
                            hotwords.as_deref(),
                        ) {
                            Ok(text) if !text.trim().is_empty() => {
                                let result = RecognitionResult {
                                    text,
                                    is_final: true,
                                    utterance_id,
                                    started_at_ms,
                                    ended_at_ms,
                                    latency_from_end_ms: ended_at_ms.saturating_sub(started_at_ms),
                                };
                                if let Err(e) = Self::emit_callback(&callback, result) {
                                    tracing::warn!(error = %e, "Sherpa offline callback failed");
                                }
                                diagnostics.try_record(DiagnosticEvent::SttJob {
                                    utterance_id,
                                    phase: SttJobPhase::Finished,
                                    scheduling_us: Some(scheduling_us),
                                    run_us: Some(run_started.elapsed().as_micros() as u64),
                                    audio_ms: None,
                                    outcome: Some("text".into()),
                                });
                            }
                            Ok(_) => diagnostics.try_record(DiagnosticEvent::SttJob {
                                utterance_id,
                                phase: SttJobPhase::Finished,
                                scheduling_us: Some(scheduling_us),
                                run_us: Some(run_started.elapsed().as_micros() as u64),
                                audio_ms: None,
                                outcome: Some("empty".into()),
                            }),
                            Err(e) => {
                                tracing::warn!(error = %e, "Sherpa offline recognition failed");
                                diagnostics.try_record(DiagnosticEvent::SttJob {
                                    utterance_id,
                                    phase: SttJobPhase::Failed,
                                    scheduling_us: Some(scheduling_us),
                                    run_us: Some(run_started.elapsed().as_micros() as u64),
                                    audio_ms: None,
                                    outcome: Some(e.to_string()),
                                });
                            }
                        }
                    })
                    .map_err(|e| AppError::Stt {
                        msg: format!("failed to spawn Sherpa offline worker: {e}"),
                    })?;
                self.backend = Some(SherpaBackend::Offline { recognizer, buffer });
                self.utterance_start_ms = 0;
                self.utterance_id = None;
            }
        }
        Ok(())
    }

    fn stop_streaming(&mut self) -> AppResult<()> {
        if !self.streaming {
            return Ok(());
        }
        self.finalize_utterance()?;
        self.backend = None;
        self.on_result = None;
        self.streaming = false;
        self.utterance_start_ms = 0;
        self.last_audio_timestamp_ms = 0;
        tracing::info!("Sherpa STT streaming stopped");
        Ok(())
    }

    fn is_streaming(&self) -> bool {
        self.streaming
    }
}

pub fn validate_sherpa_model_dir(config: &SherpaConfig) -> AppResult<()> {
    let mut sherpa = config.clone();
    align_sherpa_config(&mut sherpa)?;
    detect_model_files(&sherpa).map(|_| ())
}

/// Path + on-disk layout alignment for Sherpa before validate/load.
pub fn align_sherpa_config(sherpa: &mut SherpaConfig) -> AppResult<()> {
    model_catalog::align_sherpa_config(sherpa);
    if sherpa.model_dir.trim().is_empty() {
        return Ok(());
    }
    let dir = Path::new(sherpa.model_dir.trim());
    if dir.is_dir() {
        let resolved = resolve_sherpa_mode(dir, sherpa.mode);
        if resolved != sherpa.mode {
            tracing::info!(
                configured = ?sherpa.mode,
                resolved = ?resolved,
                dir = %dir.display(),
                "aligned Sherpa mode to model directory"
            );
            sherpa.mode = resolved;
        }
    }
    Ok(())
}

fn dir_has_prefixed_onnx(dir: &Path, prefix: &str) -> bool {
    let Ok(rd) = fs::read_dir(dir) else {
        return false;
    };
    rd.flatten().any(|entry| {
        let path = entry.path();
        path.is_file()
            && path
                .file_name()
                .and_then(|s| s.to_str())
                .is_some_and(|name| name.starts_with(prefix))
            && path
                .extension()
                .and_then(|s| s.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("onnx"))
    })
}

fn infer_sherpa_modes_from_dir_layout(dir: &Path) -> Vec<SherpaMode> {
    let folder = dir
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let has_transducer = dir_has_prefixed_onnx(dir, "encoder")
        && dir_has_prefixed_onnx(dir, "decoder")
        && dir_has_prefixed_onnx(dir, "joiner");
    let has_single_model = dir_has_prefixed_onnx(dir, "model") && dir.join("tokens.txt").is_file();

    let mut modes = Vec::new();
    if has_single_model {
        if folder.contains("nemo-ctc") || folder.contains("ctc-giga") {
            modes.push(SherpaMode::OfflineNemoCtc);
        }
        modes.push(SherpaMode::OfflineSenseVoice);
        if !modes.contains(&SherpaMode::OfflineNemoCtc) {
            modes.push(SherpaMode::OfflineNemoCtc);
        }
    }
    if has_transducer {
        if folder.contains("nemo-transducer") || folder.contains("transducer-giga") {
            modes.push(SherpaMode::OfflineNemoTransducer);
        }
        if folder.contains("streaming") {
            modes.push(SherpaMode::StreamingTransducer);
        }
        modes.push(SherpaMode::OfflineTransducer);
        if !modes.contains(&SherpaMode::OfflineNemoTransducer) {
            modes.push(SherpaMode::OfflineNemoTransducer);
        }
        if !modes.contains(&SherpaMode::StreamingTransducer) {
            modes.push(SherpaMode::StreamingTransducer);
        }
    }
    modes
}

fn resolve_sherpa_mode(dir: &Path, preferred: SherpaMode) -> SherpaMode {
    if detect_model_files_for_mode(dir, preferred).is_ok() {
        return preferred;
    }
    let path_inferred =
        model_catalog::infer_sherpa_mode_from_model_dir(&path_to_string(dir), preferred);
    if path_inferred != preferred && detect_model_files_for_mode(dir, path_inferred).is_ok() {
        return path_inferred;
    }
    for mode in infer_sherpa_modes_from_dir_layout(dir) {
        if mode != preferred && detect_model_files_for_mode(dir, mode).is_ok() {
            return mode;
        }
    }
    preferred
}

fn mode_supports_hotwords(mode: SherpaMode) -> bool {
    matches!(
        mode,
        SherpaMode::StreamingTransducer
            | SherpaMode::OfflineTransducer
            | SherpaMode::OfflineNemoTransducer
    )
}

fn create_online_recognizer(
    config: &SherpaConfig,
    files: &StreamingTransducerFiles,
) -> AppResult<OnlineRecognizer> {
    let mut recognizer_config = OnlineRecognizerConfig::default();
    recognizer_config.model_config.transducer.encoder = Some(files.encoder.clone());
    recognizer_config.model_config.transducer.decoder = Some(files.decoder.clone());
    recognizer_config.model_config.transducer.joiner = Some(files.joiner.clone());
    recognizer_config.model_config.tokens = Some(files.tokens.clone());
    recognizer_config.model_config.num_threads = config.num_threads;
    recognizer_config.decoding_method = Some(config.decoding_method.clone());
    recognizer_config.hotwords_score = config.hotwords_score;
    recognizer_config.enable_endpoint = true;
    OnlineRecognizer::create(&recognizer_config).ok_or_else(|| AppError::Stt {
        msg: format!(
            "failed to create Sherpa online recognizer: {}",
            config.model_dir
        ),
    })
}

fn offline_decoding_method(config: &SherpaConfig, files: &OfflineModelFiles) -> String {
    if matches!(
        files,
        OfflineModelFiles::NemoCtc(_) | OfflineModelFiles::SenseVoice(_)
    ) {
        "greedy_search".into()
    } else {
        config.decoding_method.clone()
    }
}

fn create_offline_recognizer(
    config: &SherpaConfig,
    files: &OfflineModelFiles,
) -> AppResult<OfflineRecognizer> {
    let mut recognizer_config = OfflineRecognizerConfig::default();
    match files {
        OfflineModelFiles::Transducer(files) => {
            recognizer_config.model_config.transducer = OfflineTransducerModelConfig {
                encoder: Some(files.encoder.clone()),
                decoder: Some(files.decoder.clone()),
                joiner: Some(files.joiner.clone()),
            };
            recognizer_config.model_config.tokens = Some(files.tokens.clone());
        }
        OfflineModelFiles::SenseVoice(files) => {
            recognizer_config.model_config.sense_voice = OfflineSenseVoiceModelConfig {
                model: Some(files.model.clone()),
                language: Some(config.language.clone()),
                use_itn: true,
            };
            recognizer_config.model_config.tokens = Some(files.tokens.clone());
        }
        OfflineModelFiles::NemoCtc(files) => {
            recognizer_config.feat_config.feature_dim = NEMO_GIGAAM_FEATURE_DIM;
            recognizer_config.model_config.nemo_ctc = OfflineNemoEncDecCtcModelConfig {
                model: Some(files.model.clone()),
            };
            recognizer_config.model_config.tokens = Some(files.tokens.clone());
        }
        OfflineModelFiles::NemoTransducer(files) => {
            recognizer_config.feat_config.feature_dim = NEMO_GIGAAM_FEATURE_DIM;
            recognizer_config.model_config.transducer = OfflineTransducerModelConfig {
                encoder: Some(files.encoder.clone()),
                decoder: Some(files.decoder.clone()),
                joiner: Some(files.joiner.clone()),
            };
            recognizer_config.model_config.tokens = Some(files.tokens.clone());
            recognizer_config.model_config.model_type = Some("nemo_transducer".into());
        }
    }
    recognizer_config.model_config.num_threads = config.num_threads;
    let decoding_method = offline_decoding_method(config, files);
    recognizer_config.decoding_method = Some(decoding_method);
    recognizer_config.hotwords_score = config.hotwords_score;

    OfflineRecognizer::create(&recognizer_config).ok_or_else(|| AppError::Stt {
        msg: format!(
            "failed to create Sherpa offline recognizer: {}",
            config.model_dir
        ),
    })
}

fn recognize_offline(
    recognizer: &OfflineRecognizer,
    samples: &[f32],
    hotwords: Option<&str>,
) -> AppResult<String> {
    let stream = match hotwords {
        Some(value) => recognizer.create_stream_with_hotwords(value),
        None => recognizer.create_stream(),
    };
    stream.accept_waveform(TARGET_SAMPLE_RATE as i32, samples);
    recognizer.decode(&stream);
    let result = stream.get_result().ok_or_else(|| AppError::Stt {
        msg: "Sherpa offline recognizer returned no result".into(),
    })?;
    Ok(result.text)
}

fn normalize_hotword_token(token: &str) -> String {
    token
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn build_hotwords(phrases: Vec<String>, mode: SherpaHotwordsMode) -> Option<String> {
    let mut unique = BTreeSet::new();
    match mode {
        SherpaHotwordsMode::Phrases => {
            for phrase in phrases {
                let trimmed = phrase.trim();
                if !trimmed.is_empty() {
                    unique.insert(trimmed.to_string());
                }
            }
        }
        SherpaHotwordsMode::Words => {
            for phrase in phrases {
                for token in phrase.split_whitespace() {
                    let normalized = normalize_hotword_token(token);
                    if !normalized.is_empty() {
                        unique.insert(normalized);
                    }
                }
            }
        }
    }
    if unique.is_empty() {
        None
    } else {
        Some(unique.into_iter().collect::<Vec<_>>().join("\n"))
    }
}

fn detect_model_files(config: &SherpaConfig) -> AppResult<SherpaModelFiles> {
    let dir = Path::new(&config.model_dir);
    if config.model_dir.trim().is_empty() {
        return Err(AppError::Stt {
            msg: "Sherpa model dir is empty".into(),
        });
    }
    if !dir.is_dir() {
        return Err(AppError::Stt {
            msg: format!("Sherpa model dir not found: {}", dir.display()),
        });
    }

    let mode = resolve_sherpa_mode(dir, config.mode);
    detect_model_files_for_mode(dir, mode)
}

fn detect_model_files_for_mode(dir: &Path, mode: SherpaMode) -> AppResult<SherpaModelFiles> {
    match mode {
        SherpaMode::StreamingTransducer => Ok(SherpaModelFiles::StreamingTransducer(
            detect_transducer_files(dir)?,
        )),
        SherpaMode::OfflineTransducer => Ok(SherpaModelFiles::OfflineTransducer(
            detect_transducer_files(dir)?,
        )),
        SherpaMode::OfflineSenseVoice => Ok(SherpaModelFiles::OfflineSenseVoice(
            OfflineSenseVoiceFiles {
                model: detect_one(dir, "model", "onnx")?,
                tokens: detect_exact(dir, "tokens.txt")?,
            },
        )),
        SherpaMode::OfflineNemoCtc => Ok(SherpaModelFiles::OfflineNemoCtc(OfflineNemoCtcFiles {
            model: detect_one(dir, "model", "onnx")?,
            tokens: detect_exact(dir, "tokens.txt")?,
        })),
        SherpaMode::OfflineNemoTransducer => Ok(SherpaModelFiles::OfflineNemoTransducer(
            detect_transducer_files(dir)?,
        )),
    }
}

fn detect_transducer_files(dir: &Path) -> AppResult<StreamingTransducerFiles> {
    Ok(StreamingTransducerFiles {
        encoder: detect_one(dir, "encoder", "onnx")?,
        decoder: detect_one(dir, "decoder", "onnx")?,
        joiner: detect_one(dir, "joiner", "onnx")?,
        tokens: detect_exact(dir, "tokens.txt")?,
    })
}

fn detect_exact(dir: &Path, file_name: &str) -> AppResult<String> {
    let path = dir.join(file_name);
    if path.is_file() {
        return Ok(path_to_string(&path));
    }
    Err(AppError::Stt {
        msg: format!("Sherpa model file not found: {}", path.display()),
    })
}

fn detect_one(dir: &Path, prefix: &str, extension: &str) -> AppResult<String> {
    let mut matches = Vec::new();
    let rd = fs::read_dir(dir).map_err(|e| AppError::Stt {
        msg: format!("failed to read Sherpa model dir {}: {e}", dir.display()),
    })?;
    for entry in rd.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        let has_extension = path
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|s| s.eq_ignore_ascii_case(extension));
        if name.starts_with(prefix) && has_extension {
            matches.push(path);
        }
    }
    matches.sort();
    if matches.is_empty() {
        return Err(AppError::Stt {
            msg: format!(
                "Sherpa model file matching {prefix}*.{extension} not found in {}",
                dir.display()
            ),
        });
    }
    if matches.len() == 1 {
        return Ok(path_to_string(&matches[0]));
    }

    let int8_matches: Vec<&PathBuf> = matches
        .iter()
        .filter(|path| {
            path.file_name()
                .and_then(|s| s.to_str())
                .is_some_and(|name| name.contains(".int8."))
        })
        .collect();
    if int8_matches.len() == 1 {
        return Ok(path_to_string(int8_matches[0]));
    }

    Err(AppError::Stt {
        msg: format!(
            "Sherpa model file matching {prefix}*.{extension} is ambiguous in {}: {}",
            dir.display(),
            matches
                .iter()
                .map(|p| p.file_name().and_then(|s| s.to_str()).unwrap_or_default())
                .collect::<Vec<_>>()
                .join(", ")
        ),
    })
}

fn path_to_string(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(path: &Path) {
        fs::write(path, []).unwrap();
    }

    fn config(dir: &Path, mode: SherpaMode) -> SherpaConfig {
        SherpaConfig {
            mode,
            model_dir: path_to_string(dir),
            ..SherpaConfig::default()
        }
    }

    #[test]
    fn detects_streaming_transducer_files() {
        let temp = tempfile::tempdir().unwrap();
        touch(&temp.path().join("encoder.onnx"));
        touch(&temp.path().join("decoder.int8.onnx"));
        touch(&temp.path().join("joiner.onnx"));
        touch(&temp.path().join("tokens.txt"));

        let files =
            detect_model_files(&config(temp.path(), SherpaMode::StreamingTransducer)).unwrap();
        assert!(matches!(files, SherpaModelFiles::StreamingTransducer(_)));
    }

    #[test]
    fn detects_offline_sense_voice_files() {
        let temp = tempfile::tempdir().unwrap();
        touch(&temp.path().join("model.int8.onnx"));
        touch(&temp.path().join("tokens.txt"));

        let files =
            detect_model_files(&config(temp.path(), SherpaMode::OfflineSenseVoice)).unwrap();
        assert!(matches!(files, SherpaModelFiles::OfflineSenseVoice(_)));
    }

    #[test]
    fn detects_offline_nemo_ctc_files() {
        let temp = tempfile::tempdir().unwrap();
        touch(&temp.path().join("model.int8.onnx"));
        touch(&temp.path().join("tokens.txt"));

        let files = detect_model_files(&config(temp.path(), SherpaMode::OfflineNemoCtc)).unwrap();
        assert!(matches!(files, SherpaModelFiles::OfflineNemoCtc(_)));
    }

    #[test]
    fn resolves_nemo_ctc_when_transducer_mode_configured() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp
            .path()
            .join("sherpa-onnx-nemo-ctc-giga-am-v3-russian-2025-12-16");
        fs::create_dir_all(&dir).unwrap();
        touch(&dir.join("model.int8.onnx"));
        touch(&dir.join("tokens.txt"));

        let mut cfg = config(&dir, SherpaMode::OfflineTransducer);
        align_sherpa_config(&mut cfg).unwrap();
        assert_eq!(cfg.mode, SherpaMode::OfflineNemoCtc);
        let files = detect_model_files(&cfg).unwrap();
        assert!(matches!(files, SherpaModelFiles::OfflineNemoCtc(_)));
    }

    #[test]
    fn detects_offline_transducer_files() {
        let temp = tempfile::tempdir().unwrap();
        touch(&temp.path().join("encoder.int8.onnx"));
        touch(&temp.path().join("decoder.int8.onnx"));
        touch(&temp.path().join("joiner.int8.onnx"));
        touch(&temp.path().join("tokens.txt"));

        let files =
            detect_model_files(&config(temp.path(), SherpaMode::OfflineTransducer)).unwrap();
        assert!(matches!(files, SherpaModelFiles::OfflineTransducer(_)));
    }

    #[test]
    fn missing_model_file_is_error() {
        let temp = tempfile::tempdir().unwrap();
        touch(&temp.path().join("tokens.txt"));

        let err =
            detect_model_files(&config(temp.path(), SherpaMode::OfflineSenseVoice)).unwrap_err();
        assert!(matches!(err, AppError::Stt { .. }));
    }

    #[test]
    fn ambiguous_model_file_is_error() {
        let temp = tempfile::tempdir().unwrap();
        touch(&temp.path().join("model.onnx"));
        touch(&temp.path().join("model.alt.onnx"));
        touch(&temp.path().join("tokens.txt"));

        let err =
            detect_model_files(&config(temp.path(), SherpaMode::OfflineSenseVoice)).unwrap_err();
        assert!(matches!(err, AppError::Stt { .. }));
    }

    #[test]
    fn prefers_single_int8_model_when_fp32_is_also_present() {
        let temp = tempfile::tempdir().unwrap();
        touch(&temp.path().join("model.onnx"));
        touch(&temp.path().join("model.int8.onnx"));
        touch(&temp.path().join("tokens.txt"));

        let files =
            detect_model_files(&config(temp.path(), SherpaMode::OfflineSenseVoice)).unwrap();
        let SherpaModelFiles::OfflineSenseVoice(files) = files else {
            panic!("expected offline SenseVoice files");
        };
        assert!(files.model.ends_with("model.int8.onnx"));
    }

    #[test]
    fn grammar_update_builds_hotwords() {
        let temp = tempfile::tempdir().unwrap();
        touch(&temp.path().join("model.onnx"));
        touch(&temp.path().join("tokens.txt"));
        let stt = SttConfig {
            engine: mech_comm_application::dto::SttEngineKind::Sherpa,
            sherpa: config(temp.path(), SherpaMode::OfflineSenseVoice),
            ..SttConfig::default()
        };
        let mut engine = SherpaSttEngine::new(&stt).unwrap();
        assert!(engine
            .set_command_grammar_phrases(vec![" отряд ".into(), "атакуй".into(), "отряд".into()])
            .is_ok());
        assert_eq!(engine.hotwords.as_deref(), Some("атакуй\nотряд"));
        assert!(!engine.is_streaming());
    }

    #[test]
    fn nemo_ctc_mode_does_not_support_hotwords() {
        assert!(!mode_supports_hotwords(SherpaMode::OfflineNemoCtc));
        assert!(!mode_supports_hotwords(SherpaMode::OfflineSenseVoice));
        assert!(mode_supports_hotwords(SherpaMode::OfflineTransducer));
        assert!(mode_supports_hotwords(SherpaMode::OfflineNemoTransducer));
    }

    #[test]
    fn words_mode_splits_phrase_tokens_for_hotwords() {
        let temp = tempfile::tempdir().unwrap();
        touch(&temp.path().join("model.onnx"));
        touch(&temp.path().join("tokens.txt"));
        let stt = SttConfig {
            engine: mech_comm_application::dto::SttEngineKind::Sherpa,
            sherpa: SherpaConfig {
                hotwords_mode: SherpaHotwordsMode::Words,
                ..config(temp.path(), SherpaMode::OfflineSenseVoice)
            },
            ..SttConfig::default()
        };
        let mut engine = SherpaSttEngine::new(&stt).unwrap();
        assert!(engine
            .set_command_grammar_phrases(vec!["весь отряд".into(), "атакуй цель".into()])
            .is_ok());
        assert_eq!(
            engine.hotwords.as_deref(),
            Some("атакуй\nвесь\nотряд\nцель")
        );
    }

    #[test]
    #[ignore = "requires local GigaAM CTC model"]
    fn giga_ctc_rejects_modified_beam_search_in_config_but_engine_normalizes() {
        let model_dir = std::env::var("SHERPA_ONNX_MODEL_DIR").unwrap_or_else(|_| {
            "./models/sherpa-onnx-nemo-ctc-giga-am-v3-russian-2025-12-16".into()
        });
        let mut sherpa = SherpaConfig {
            mode: SherpaMode::OfflineNemoCtc,
            model_dir,
            language: "ru".into(),
            num_threads: 2,
            decoding_method: "modified_beam_search".into(),
            ..SherpaConfig::default()
        };
        align_sherpa_config(&mut sherpa).unwrap();
        assert_eq!(sherpa.decoding_method, "greedy_search");
        let config = SttConfig {
            engine: mech_comm_application::dto::SttEngineKind::Sherpa,
            sherpa,
            ..SttConfig::default()
        };
        let mut engine = SherpaSttEngine::new(&config).expect("Sherpa model load");
        engine.start_streaming(Box::new(|_| {})).expect("start");
        engine.stop_streaming().expect("stop");
    }

    #[test]
    #[ignore = "requires SHERPA_ONNX_MODEL_DIR pointing to a local Sherpa model directory"]
    fn integration_start_stop_lifecycle() {
        let model_dir = std::env::var("SHERPA_ONNX_MODEL_DIR")
            .expect("set SHERPA_ONNX_MODEL_DIR to a local Sherpa model directory");
        let mode = match std::env::var("SHERPA_ONNX_MODE").as_deref() {
            Ok("offline_transducer") => SherpaMode::OfflineTransducer,
            Ok("offline_sense_voice") => SherpaMode::OfflineSenseVoice,
            Ok("offline_nemo_ctc") => SherpaMode::OfflineNemoCtc,
            Ok("offline_nemo_transducer") => SherpaMode::OfflineNemoTransducer,
            _ => SherpaMode::StreamingTransducer,
        };
        let config = SttConfig {
            engine: mech_comm_application::dto::SttEngineKind::Sherpa,
            sherpa: SherpaConfig {
                mode,
                model_dir,
                ..SherpaConfig::default()
            },
            ..SttConfig::default()
        };
        let mut engine = SherpaSttEngine::new(&config).expect("Sherpa model load");
        engine.start_streaming(Box::new(|_| {})).expect("start");
        assert!(engine.is_streaming());
        engine.stop_streaming().expect("stop");
        assert!(!engine.is_streaming());
    }
}
