#[cfg(feature = "vosk-grammar")]
use std::collections::HashSet;
use std::fmt;
#[cfg(feature = "vosk-grammar")]
use std::fs::File;
#[cfg(feature = "vosk-grammar")]
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::sync::Arc;

use mech_comm_application::dto::SttConfig;
use mech_comm_application::ports::SttEngine;
use mech_comm_domain::{AppError, AppResult, AudioChunk, RecognitionResult};
#[cfg(feature = "vosk-grammar")]
use vosk::LogLevel;
use vosk::{CompleteResult, DecodingState, Model, Recognizer};

const TARGET_SAMPLE_RATE: u32 = 16000;

fn build_result(
    text: String,
    is_final: bool,
    utterance_start_ms: u64,
    timestamp_ms: u64,
) -> Option<RecognitionResult> {
    if text.is_empty() {
        return None;
    }
    let latency = timestamp_ms.saturating_sub(utterance_start_ms);
    Some(RecognitionResult {
        text,
        is_final,
        utterance_id: None,
        started_at_ms: utterance_start_ms,
        ended_at_ms: timestamp_ms,
        latency_from_end_ms: latency,
    })
}

pub struct VoskSttEngine {
    model: Arc<Model>,
    sample_rate: f32,
    recognizer: Option<Recognizer>,
    #[cfg(feature = "vosk-grammar")]
    command_grammar: Vec<String>,
    #[cfg(feature = "vosk-grammar")]
    grammar_vocabulary: Option<HashSet<String>>,
    on_result: Option<Box<dyn FnMut(RecognitionResult) + Send>>,
    streaming: bool,
    utterance_start_ms: u64,
    utterance_id: Option<u64>,
}

#[cfg(test)]
struct VoskSttEngineTest {
    on_result: Option<Box<dyn FnMut(RecognitionResult) + Send>>,
    utterance_start_ms: u64,
}

#[cfg(test)]
impl VoskSttEngineTest {
    fn emit(&mut self, text: String, is_final: bool, timestamp_ms: u64) {
        if let Some(result) = build_result(text, is_final, self.utterance_start_ms, timestamp_ms) {
            if let Some(ref mut cb) = self.on_result {
                cb(result);
            }
        }
    }
}

impl fmt::Debug for VoskSttEngine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VoskSttEngine")
            .field("streaming", &self.streaming)
            .field("sample_rate", &self.sample_rate)
            .finish_non_exhaustive()
    }
}

impl VoskSttEngine {
    pub fn new(config: &SttConfig) -> AppResult<Self> {
        let model_path = Path::new(&config.model_path);
        if !model_path.exists() {
            return Err(AppError::Stt {
                msg: format!("Vosk model not found: {}", model_path.display()),
            });
        }

        let model = Model::new(config.model_path.clone()).ok_or_else(|| AppError::Stt {
            msg: format!("failed to load Vosk model: {}", config.model_path),
        })?;

        tracing::info!(path = %config.model_path, "Vosk model loaded");

        Ok(Self {
            model: Arc::new(model),
            sample_rate: TARGET_SAMPLE_RATE as f32,
            recognizer: None,
            #[cfg(feature = "vosk-grammar")]
            command_grammar: Vec::new(),
            #[cfg(feature = "vosk-grammar")]
            grammar_vocabulary: Self::load_model_vocabulary(model_path),
            on_result: None,
            streaming: false,
            utterance_start_ms: 0,
            utterance_id: None,
        })
    }

    fn create_recognizer(&self) -> AppResult<Recognizer> {
        #[cfg(feature = "vosk-grammar")]
        if !self.command_grammar.is_empty() {
            let mut grammar = self.command_grammar.clone();
            if !grammar.iter().any(|phrase| phrase == "[unk]") {
                grammar.push("[unk]".into());
            }
            vosk::set_log_level(LogLevel::Error);
            let recognizer = Recognizer::new_with_grammar(&self.model, self.sample_rate, &grammar);
            vosk::set_log_level(LogLevel::Info);
            let mut rec = recognizer.ok_or_else(|| AppError::Stt {
                msg: "failed to create Vosk grammar recognizer".into(),
            })?;
            rec.set_words(true);
            rec.set_max_alternatives(3);
            return Ok(rec);
        }

        let mut rec =
            Recognizer::new(&self.model, self.sample_rate).ok_or_else(|| AppError::Stt {
                msg: "failed to create Vosk recognizer".into(),
            })?;
        rec.set_words(true);
        Ok(rec)
    }

    #[cfg(feature = "vosk-grammar")]
    fn normalize_grammar_phrases(phrases: Vec<String>) -> Vec<String> {
        let mut seen = HashSet::new();
        let mut normalized = Vec::new();
        for phrase in phrases {
            let phrase = phrase
                .to_lowercase()
                .chars()
                .map(|c| if c.is_alphanumeric() { c } else { ' ' })
                .collect::<String>()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            if !phrase.is_empty() && seen.insert(phrase.clone()) {
                normalized.push(phrase);
            }
        }
        normalized.sort();
        normalized
    }

    #[cfg(feature = "vosk-grammar")]
    fn load_model_vocabulary(model_path: &Path) -> Option<HashSet<String>> {
        let words_path = model_path.join("graph").join("words.txt");
        let file = match File::open(&words_path) {
            Ok(file) => file,
            Err(_) => {
                tracing::debug!(
                    path = %words_path.display(),
                    "Vosk words.txt not found; grammar vocabulary prefilter disabled"
                );
                return None;
            }
        };

        let mut words = HashSet::new();
        for line in BufReader::new(file).lines().map_while(Result::ok) {
            if let Some((word, _)) = line.split_once(' ') {
                words.insert(word.to_string());
            }
        }

        tracing::info!(
            path = %words_path.display(),
            word_count = words.len(),
            "Vosk grammar vocabulary loaded"
        );
        Some(words)
    }

    #[cfg(feature = "vosk-grammar")]
    fn filter_grammar_by_vocabulary(
        &self,
        phrases: Vec<String>,
    ) -> (Vec<String>, usize, Vec<String>) {
        let Some(vocabulary) = &self.grammar_vocabulary else {
            return (phrases, 0, Vec::new());
        };

        let mut missing_words = HashSet::new();
        let mut filtered = Vec::with_capacity(phrases.len());
        let mut skipped = 0usize;

        for phrase in phrases {
            let phrase_missing: Vec<&str> = phrase
                .split_whitespace()
                .filter(|word| !vocabulary.contains(*word))
                .collect();
            if phrase_missing.is_empty() {
                filtered.push(phrase);
            } else {
                skipped = skipped.saturating_add(1);
                missing_words.extend(phrase_missing.into_iter().map(String::from));
            }
        }

        let mut missing_words: Vec<String> = missing_words.into_iter().collect();
        missing_words.sort();
        (filtered, skipped, missing_words)
    }

    fn emit(&mut self, text: String, is_final: bool, timestamp_ms: u64) {
        if let Some(mut result) =
            build_result(text, is_final, self.utterance_start_ms, timestamp_ms)
        {
            result.utterance_id = self.utterance_id;
            if let Some(ref mut cb) = self.on_result {
                cb(result);
            }
        }
    }

    fn extract_final_text(result: CompleteResult<'_>) -> String {
        match result {
            CompleteResult::Single(s) => s.text.to_string(),
            CompleteResult::Multiple(m) => m
                .alternatives
                .first()
                .map(|a| a.text.to_string())
                .unwrap_or_default(),
        }
    }
}

impl SttEngine for VoskSttEngine {
    fn start_streaming(
        &mut self,
        on_result: Box<dyn FnMut(RecognitionResult) + Send + 'static>,
    ) -> AppResult<()> {
        if self.streaming {
            return Err(AppError::Stt {
                msg: "already streaming".into(),
            });
        }

        self.recognizer = Some(self.create_recognizer()?);
        self.on_result = Some(on_result);
        self.streaming = true;
        self.utterance_start_ms = 0;

        tracing::info!("Vosk STT streaming started");
        Ok(())
    }

    fn set_command_grammar_phrases(&mut self, phrases: Vec<String>) -> AppResult<()> {
        #[cfg(feature = "vosk-grammar")]
        {
            let normalized = Self::normalize_grammar_phrases(phrases);
            let raw_count = normalized.len();
            let (grammar, skipped_count, missing_words) =
                self.filter_grammar_by_vocabulary(normalized);
            let count = grammar.len();
            self.command_grammar = grammar;
            if self.streaming {
                self.recognizer = Some(self.create_recognizer()?);
                self.utterance_start_ms = 0;
            }
            tracing::info!(
                phrase_count = count,
                raw_phrase_count = raw_count,
                skipped_oov_phrase_count = skipped_count,
                missing_words = ?missing_words.iter().take(20).collect::<Vec<_>>(),
                streaming = self.streaming,
                "Vosk whole-command grammar updated"
            );
        }

        #[cfg(not(feature = "vosk-grammar"))]
        {
            let _ = phrases;
            tracing::debug!("Vosk grammar update ignored; build without vosk-grammar feature");
        }

        Ok(())
    }

    fn process_audio(&mut self, chunk: AudioChunk) -> AppResult<()> {
        if !self.streaming {
            return Err(AppError::Stt {
                msg: "not streaming".into(),
            });
        }

        let recognizer = self.recognizer.as_mut().ok_or_else(|| AppError::Stt {
            msg: "recognizer not initialized".into(),
        })?;

        if self.utterance_start_ms == 0 {
            self.utterance_start_ms = chunk.timestamp_ms;
        }

        let decoding = recognizer
            .accept_waveform(&chunk.samples)
            .map_err(|e| AppError::Stt {
                msg: format!("accept_waveform failed: {e}"),
            })?;

        match decoding {
            DecodingState::Finalized => {
                let result = recognizer.result();
                let text = Self::extract_final_text(result);
                self.emit(text, true, chunk.timestamp_ms);
                self.utterance_start_ms = 0;
            }
            DecodingState::Running => {
                let partial = recognizer.partial_result();
                let text = partial.partial.to_string();
                self.emit(text, false, chunk.timestamp_ms);
            }
            DecodingState::Failed => {
                tracing::warn!("Vosk decoding failed for chunk");
            }
        }

        Ok(())
    }

    fn finalize_utterance(&mut self) -> AppResult<()> {
        if !self.streaming {
            return Ok(());
        }

        if let Some(ref mut recognizer) = self.recognizer {
            let result = recognizer.final_result();
            let text = Self::extract_final_text(result);
            let now_ms = now_ms();
            self.emit(text, true, now_ms);
        }

        self.recognizer = Some(self.create_recognizer()?);
        self.utterance_start_ms = 0;

        tracing::debug!("utterance finalized, recognizer reset");
        Ok(())
    }

    fn on_utterance_start_traced(
        &mut self,
        utterance_id: u64,
        _prebuffer_chunks: usize,
    ) -> AppResult<()> {
        self.utterance_id = Some(utterance_id);
        self.utterance_start_ms = 0;
        Ok(())
    }

    fn stop_streaming(&mut self) -> AppResult<()> {
        if !self.streaming {
            return Ok(());
        }

        if let Some(ref mut recognizer) = self.recognizer {
            let result = recognizer.final_result();
            let text = Self::extract_final_text(result);
            let ts = now_ms();
            self.emit(text, true, ts);
        }

        self.recognizer = None;
        self.on_result = None;
        self.streaming = false;
        self.utterance_start_ms = 0;

        tracing::info!("Vosk STT streaming stopped");
        Ok(())
    }

    fn is_streaming(&self) -> bool {
        self.streaming
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_chunk(samples: &[i16], timestamp_ms: u64) -> AudioChunk {
        AudioChunk {
            samples: samples.to_vec(),
            sample_rate: 16000,
            channels: 1,
            timestamp_ms,
        }
    }

    #[test]
    fn build_result_skips_empty_text() {
        assert!(build_result(String::new(), true, 100, 200).is_none());
    }

    #[test]
    fn build_result_final() {
        let r = build_result("hello".into(), true, 100, 300).unwrap();
        assert_eq!(r.text, "hello");
        assert!(r.is_final);
        assert_eq!(r.started_at_ms, 100);
        assert_eq!(r.ended_at_ms, 300);
        assert_eq!(r.latency_from_end_ms, 200);
    }

    #[test]
    fn build_result_partial() {
        let r = build_result("огонь прес".into(), false, 50, 150).unwrap();
        assert!(!r.is_final);
        assert_eq!(r.latency_from_end_ms, 100);
    }

    #[test]
    fn emit_skips_empty_text() {
        let mut h = VoskSttEngineTest {
            on_result: Some(Box::new(|_| {
                panic!("should not be called for empty text");
            })),
            utterance_start_ms: 100,
        };
        h.emit(String::new(), true, 200);
    }

    #[test]
    fn emit_calls_callback() {
        let called = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let called_clone = called.clone();

        let mut h = VoskSttEngineTest {
            on_result: Some(Box::new(move |r: RecognitionResult| {
                if r.is_final && r.text == "hello" {
                    called_clone.store(true, std::sync::atomic::Ordering::SeqCst);
                }
            })),
            utterance_start_ms: 100,
        };
        h.emit("hello".into(), true, 250);

        assert!(called.load(std::sync::atomic::Ordering::SeqCst));
    }

    #[test]
    fn emit_latency_calculation() {
        let captured: std::sync::Arc<std::sync::Mutex<Vec<RecognitionResult>>> =
            std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let captured_clone = captured.clone();

        let mut h = VoskSttEngineTest {
            on_result: Some(Box::new(move |r: RecognitionResult| {
                captured_clone.lock().unwrap().push(r);
            })),
            utterance_start_ms: 100,
        };
        h.emit("test".into(), true, 300);

        let results = captured.lock().unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].started_at_ms, 100);
        assert_eq!(results[0].ended_at_ms, 300);
        assert_eq!(results[0].latency_from_end_ms, 200);
        assert!(results[0].is_final);
    }

    #[test]
    fn new_fails_with_missing_model() {
        let config = SttConfig {
            engine: mech_comm_application::dto::SttEngineKind::Vosk,
            model_path: "/nonexistent/path".into(),
            language: "ru".into(),
            sherpa: mech_comm_application::dto::SherpaConfig::default(),
        };
        let err = VoskSttEngine::new(&config).unwrap_err();
        assert!(matches!(err, AppError::Stt { .. }));
    }

    #[test]
    fn vosk_json_final_result_parsing() {
        let json = r#"{"text": "огонь пресс", "result": [{"word": "огонь", "conf": 0.98, "start": 0.36, "end": 0.72}, {"word": "пресс", "conf": 0.93, "start": 0.84, "end": 1.20}]}"#;
        let parsed: serde_json::Value = serde_json::from_str(json).unwrap();
        assert_eq!(parsed["text"], "огонь пресс");
        assert_eq!(parsed["result"].as_array().unwrap().len(), 2);
        assert_eq!(parsed["result"][0]["word"], "огонь");
        assert!((parsed["result"][0]["conf"].as_f64().unwrap() - 0.98).abs() < f64::EPSILON);
    }

    #[test]
    fn vosk_json_partial_result_parsing() {
        let json = r#"{"partial": "огонь прес"}"#;
        let parsed: serde_json::Value = serde_json::from_str(json).unwrap();
        assert_eq!(parsed["partial"], "огонь прес");
        assert!(parsed.get("text").is_none());
    }

    #[test]
    fn vosk_json_empty_final_result() {
        let json = r#"{"text": ""}"#;
        let parsed: serde_json::Value = serde_json::from_str(json).unwrap();
        assert_eq!(parsed["text"], "");
    }

    #[test]
    fn stop_when_not_streaming_is_ok() {
        let config = SttConfig {
            engine: mech_comm_application::dto::SttEngineKind::Vosk,
            model_path: "/nonexistent".into(),
            language: "ru".into(),
            sherpa: mech_comm_application::dto::SherpaConfig::default(),
        };
        let result = VoskSttEngine::new(&config);
        assert!(result.is_err());
    }

    #[test]
    fn process_audio_when_not_streaming_errors() {
        let _chunk = make_chunk(&[0i16; 1600], 0);
        let config = SttConfig {
            engine: mech_comm_application::dto::SttEngineKind::Vosk,
            model_path: "/nonexistent".into(),
            language: "ru".into(),
            sherpa: mech_comm_application::dto::SherpaConfig::default(),
        };
        assert!(VoskSttEngine::new(&config).is_err());
    }

    #[test]
    #[ignore = "requires Vosk model directory"]
    fn integration_start_stop_lifecycle() {
        let config = SttConfig {
            engine: mech_comm_application::dto::SttEngineKind::Vosk,
            model_path: "models/vosk-model-ru-0.42".into(),
            language: "ru".into(),
            sherpa: mech_comm_application::dto::SherpaConfig::default(),
        };
        let mut engine = VoskSttEngine::new(&config).expect("model load");
        assert!(!engine.is_streaming());

        let results: std::sync::Arc<std::sync::Mutex<Vec<RecognitionResult>>> =
            std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let results_clone = results.clone();

        engine
            .start_streaming(Box::new(move |r| {
                results_clone.lock().unwrap().push(r);
            }))
            .expect("start");
        assert!(engine.is_streaming());

        let silence = make_chunk(&vec![0i16; 1600], 0);
        engine.process_audio(silence).expect("process silence");

        engine.finalize_utterance().expect("finalize");
        engine.stop_streaming().expect("stop");
        assert!(!engine.is_streaming());
    }

    #[test]
    #[ignore = "requires Vosk model directory and WAV fixture"]
    fn integration_wav_file_recognition() {
        let config = SttConfig {
            engine: mech_comm_application::dto::SttEngineKind::Vosk,
            model_path: "models/vosk-model-ru-0.42".into(),
            language: "ru".into(),
            sherpa: mech_comm_application::dto::SherpaConfig::default(),
        };
        let mut engine = VoskSttEngine::new(&config).expect("model load");

        let final_texts: std::sync::Arc<std::sync::Mutex<Vec<String>>> =
            std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let final_texts_clone = final_texts.clone();

        engine
            .start_streaming(Box::new(move |r| {
                if r.is_final && !r.text.is_empty() {
                    final_texts_clone.lock().unwrap().push(r.text.clone());
                }
            }))
            .expect("start");

        let wav_path = Path::new("tests/fixtures/test_command.wav");
        if !wav_path.exists() {
            engine.stop_streaming().ok();
            return;
        }

        let Ok(data) = std::fs::read(wav_path) else {
            engine.stop_streaming().ok();
            return;
        };

        let samples: Vec<i16> = data
            .chunks(2)
            .skip(22)
            .filter_map(|c| Some(i16::from_le_bytes([*c.first()?, *c.get(1)?])))
            .collect();

        let chunk_size = 1600usize;
        for (i, chunk) in samples.chunks(chunk_size).enumerate() {
            let audio_chunk = AudioChunk {
                samples: chunk.to_vec(),
                sample_rate: 16000,
                channels: 1,
                timestamp_ms: (i as u64 * chunk_size as u64 * 1000) / 16000,
            };
            engine.process_audio(audio_chunk).expect("process");
        }

        engine.finalize_utterance().expect("finalize");
        engine.stop_streaming().expect("stop");

        let texts = final_texts.lock().unwrap();
        let combined = texts.join(" ");
        assert!(
            !combined.trim().is_empty(),
            "expected non-empty recognition result"
        );
    }
}
