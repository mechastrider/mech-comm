//! T23: End-to-end integration tests for the full voice-command pipeline.
//!
//! Tests are `#[ignore]` by default — they need:
//!   - Silero VAD model  (`models/silero_vad.onnx`)
//!   - Vosk Russian model (`models/vosk-model-small-ru-0.22/`)
//!   - WAV fixtures in `tests/fixtures/`  (16 kHz mono s16le)
//!
//! Run with:
//!
//!     cargo test -p mech-comm-integration-tests --features vosk -- --ignored

#![allow(dead_code, unused_imports)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};

use mech_comm_application::dto::{Language, LanguageHandle, PipelineEvent, SttConfig, VadConfig};
use mech_comm_application::ports::{
    AudioCapture, Clock, EventSink, KeyboardController, NoopSystemCommandEffects, SttEngine,
    VoiceActivityDetector,
};
use mech_comm_application::use_cases::{
    ExecuteCommandOptions, ExecuteCommandUseCase, StartListeningUseCase,
};
use mech_comm_domain::{
    AppResult, AudioCaptureMetrics, AudioChunk, AudioDevice, CommandAction, CommandNode,
    CommandSchema,
};
use mech_comm_infrastructure::command::PhoneticCommandAnalyzerV3;
use mech_comm_infrastructure::keyboard::NoopKeyboardController;
use mech_comm_infrastructure::vad::SileroVad;

#[cfg(feature = "vosk")]
use mech_comm_infrastructure::stt::VoskSttEngine;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

struct CollectingEventSink {
    events: Mutex<Vec<PipelineEvent>>,
}

impl CollectingEventSink {
    fn new() -> Self {
        Self {
            events: Mutex::new(Vec::new()),
        }
    }

    fn events(&self) -> Vec<PipelineEvent> {
        self.events.lock().unwrap().clone()
    }
}

impl EventSink for CollectingEventSink {
    fn emit(&self, event: PipelineEvent) {
        self.events.lock().unwrap().push(event);
    }
}

struct FakeClock {
    ms: AtomicU64,
}

impl FakeClock {
    fn new(start_ms: u64) -> Self {
        Self {
            ms: AtomicU64::new(start_ms),
        }
    }
}

impl Clock for FakeClock {
    fn now_ms(&self) -> u64 {
        self.ms.load(Ordering::Relaxed)
    }
}

type AudioCallback = Arc<Mutex<Option<Box<dyn FnMut(AudioChunk) + Send>>>>;

struct WavAudioSource {
    on_audio: AudioCallback,
    samples: Vec<i16>,
    sample_rate: u32,
    chunk_size: usize,
}

impl WavAudioSource {
    fn new(samples: Vec<i16>, sample_rate: u32, chunk_size: usize) -> Self {
        Self {
            on_audio: Arc::new(Mutex::new(None)),
            samples,
            sample_rate,
            chunk_size,
        }
    }

    fn feed_all(&self) {
        let mut guard = self.on_audio.lock().unwrap();
        let callback = match guard.as_mut() {
            Some(cb) => cb,
            None => return,
        };
        let chunk_ms = (self.chunk_size as u64 * 1000) / self.sample_rate as u64;
        for (i, chunk) in self.samples.chunks(self.chunk_size).enumerate() {
            let audio_chunk = AudioChunk {
                samples: chunk.to_vec(),
                sample_rate: self.sample_rate,
                channels: 1,
                timestamp_ms: i as u64 * chunk_ms,
            };
            callback(audio_chunk);
        }
    }
}

impl AudioCapture for WavAudioSource {
    fn start(&mut self, on_audio: Box<dyn FnMut(AudioChunk) + Send + 'static>) -> AppResult<()> {
        *self.on_audio.lock().unwrap() = Some(on_audio);
        Ok(())
    }

    fn stop(&mut self) -> AppResult<()> {
        *self.on_audio.lock().unwrap() = None;
        Ok(())
    }

    fn set_device(&mut self, _device: Option<u32>) -> AppResult<()> {
        Ok(())
    }

    fn list_devices(&self) -> AppResult<Vec<AudioDevice>> {
        Ok(vec![])
    }

    fn is_listening(&self) -> bool {
        self.on_audio.lock().unwrap().is_some()
    }

    fn metrics(&self) -> AudioCaptureMetrics {
        AudioCaptureMetrics::default()
    }
}

// ---------------------------------------------------------------------------
// WAV reader / writer
// ---------------------------------------------------------------------------

fn read_wav_pcm(path: &Path) -> std::io::Result<(Vec<i16>, u32)> {
    let data = std::fs::read(path)?;
    if data.len() < 44 || &data[0..4] != b"RIFF" || &data[8..12] != b"WAVE" {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "not a valid WAV file",
        ));
    }

    let mut sample_rate = 16000u32;
    let mut channels = 1u16;
    let mut bits_per_sample = 16u16;
    let mut audio_data: &[u8] = &[];

    let mut pos = 12usize;
    while pos + 8 <= data.len() {
        let chunk_id = &data[pos..pos + 4];
        let chunk_size = u32::from_le_bytes(data[pos + 4..pos + 8].try_into().unwrap()) as usize;
        let chunk_data_start = pos + 8;
        let chunk_data_end = chunk_data_start + chunk_size;

        if chunk_id == b"fmt " && chunk_size >= 16 {
            let fmt_data = &data[chunk_data_start..chunk_data_end.min(data.len())];
            channels = u16::from_le_bytes([fmt_data[2], fmt_data[3]]);
            sample_rate = u32::from_le_bytes([fmt_data[4], fmt_data[5], fmt_data[6], fmt_data[7]]);
            bits_per_sample = u16::from_le_bytes([fmt_data[14], fmt_data[15]]);
        } else if chunk_id == b"data" {
            audio_data = &data[chunk_data_start..chunk_data_end.min(data.len())];
        }

        pos = chunk_data_start + chunk_size;
        if !pos.is_multiple_of(2) {
            pos += 1;
        }
    }

    if bits_per_sample != 16 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("expected 16-bit WAV, got {bits_per_sample}-bit"),
        ));
    }

    let raw_samples: Vec<i16> = audio_data
        .chunks_exact(2)
        .map(|c| i16::from_le_bytes([c[0], c[1]]))
        .collect();

    let mono_samples = if channels > 1 {
        raw_samples
            .chunks_exact(channels as usize)
            .map(|ch| ch[0])
            .collect()
    } else {
        raw_samples
    };

    Ok((mono_samples, sample_rate))
}

fn write_wav(path: &Path, samples: &[i16], sample_rate: u32) -> std::io::Result<()> {
    let data_size = samples.len() * 2;
    let file_size = 36 + data_size;
    let mut out = Vec::with_capacity(44 + data_size);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(file_size as u32).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    let byte_rate = sample_rate * 2;
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data_size as u32).to_le_bytes());
    for &s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    std::fs::write(path, out)
}

fn generate_noise_samples(duration_ms: u64, sample_rate: u32) -> Vec<i16> {
    let mut state: u32 = 42;
    let num_samples = (duration_ms * sample_rate as u64 / 1000) as usize;
    (0..num_samples)
        .map(|_| {
            state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            state as i16
        })
        .collect()
}

fn generate_silence_samples(duration_ms: u64, sample_rate: u32) -> Vec<i16> {
    let num_samples = (duration_ms * sample_rate as u64 / 1000) as usize;
    vec![0i16; num_samples]
}

// ---------------------------------------------------------------------------
// Paths & profiles
// ---------------------------------------------------------------------------

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn silero_model_path() -> PathBuf {
    workspace_root().join("models").join("silero_vad.onnx")
}

fn vosk_model_path() -> PathBuf {
    workspace_root()
        .join("models")
        .join("vosk-model-small-ru-0.22")
}

fn fixtures_dir() -> PathBuf {
    workspace_root().join("tests").join("fixtures")
}

fn test_schemas() -> Vec<CommandSchema> {
    vec![
        CommandSchema::new(
            "fire",
            vec!["огонь".into(), "стрелять".into(), "открыть огонь".into()],
            CommandAction::key_press("f"),
            10,
            "Fire weapon",
        )
        .unwrap(),
        CommandSchema::new(
            "reload",
            vec!["перезарядка".into(), "перезарядить".into()],
            CommandAction::key_press("r"),
            10,
            "Reload weapon",
        )
        .unwrap(),
    ]
}

fn nodes_from_schemas(schemas: &[CommandSchema]) -> Vec<CommandNode> {
    schemas
        .iter()
        .map(|schema| {
            CommandNode::leaf(
                schema.id.clone(),
                schema.phrase_variations.clone(),
                schema.action.clone(),
                schema.priority,
                schema.description.clone(),
            )
            .expect("valid test schema should convert to leaf node")
        })
        .collect()
}

fn require_models() {
    let silero = silero_model_path();
    let vosk = vosk_model_path();
    assert!(
        silero.exists(),
        "Silero model missing: {}\n\
         Download from https://github.com/snakers4/silero-vad and place at that path.",
        silero.display(),
    );
    assert!(
        vosk.exists(),
        "Vosk model missing: {}\n\
         Download from https://alphacephei.com/vosk/models and extract at that path.",
        vosk.display(),
    );
}

fn require_fixture(name: &str) -> PathBuf {
    let path = fixtures_dir().join(name);
    assert!(
        path.exists(),
        "WAV fixture missing: {}\n\
         Record a 16 kHz mono s16le WAV with the required speech and place it at:\n  {}",
        name,
        path.display(),
    );
    path
}

fn create_vad() -> SileroVad {
    let config = VadConfig {
        model_path: Some(
            silero_model_path()
                .to_str()
                .expect("unicode path")
                .to_string(),
        ),
        ..VadConfig::default()
    };
    SileroVad::new(&config)
        .expect("Silero VAD model load failed — is models/silero_vad.onnx present?")
}

#[cfg(feature = "vosk")]
fn create_stt() -> VoskSttEngine {
    let config = SttConfig {
        model_path: vosk_model_path()
            .to_str()
            .expect("unicode path")
            .to_string(),
        ..SttConfig::default()
    };
    VoskSttEngine::new(&config)
        .expect("Vosk model load failed — is models/vosk-model-small-ru-0.22/ present?")
}

// ---------------------------------------------------------------------------
// Pipeline runner
// ---------------------------------------------------------------------------

#[cfg(feature = "vosk")]
struct PipelineRunner {
    sink: Arc<CollectingEventSink>,
    audio_source: Arc<Mutex<WavAudioSource>>,
    execute_uc: Arc<ExecuteCommandUseCase>,
}

#[cfg(feature = "vosk")]
impl PipelineRunner {
    fn new(audio_samples: Vec<i16>, sample_rate: u32) -> Self {
        let sink = Arc::new(CollectingEventSink::new());
        let clock = Arc::new(FakeClock::new(0));

        let audio_source = Arc::new(Mutex::new(WavAudioSource::new(
            audio_samples,
            sample_rate,
            512,
        )));
        let audio: Arc<Mutex<dyn AudioCapture>> = audio_source.clone();

        let vad: Arc<Mutex<Box<dyn VoiceActivityDetector>>> =
            Arc::new(Mutex::new(Box::new(create_vad())));
        let stt: Arc<Mutex<Box<dyn SttEngine>>> = Arc::new(Mutex::new(Box::new(create_stt())));

        let start_uc = StartListeningUseCase::new(audio, vad, stt, sink.clone(), clock);
        start_uc.execute().expect("StartListeningUseCase::execute");

        let keyboard: Arc<dyn KeyboardController> = Arc::new(NoopKeyboardController);
        let schemas = Arc::new(RwLock::new(test_schemas()));
        let command_nodes = {
            let schemas_snapshot = schemas.read().unwrap().clone();
            Arc::new(RwLock::new(nodes_from_schemas(&schemas_snapshot)))
        };
        let analyzer = Arc::new(PhoneticCommandAnalyzerV3::new(
            Arc::clone(&command_nodes),
            LanguageHandle::new(Language::Ru),
            4,
            0.5,
            8,
            5,
            3,
        ));
        let execute_uc = Arc::new(ExecuteCommandUseCase::new(
            keyboard,
            analyzer,
            sink.clone(),
            schemas,
            ExecuteCommandOptions::default(),
            Arc::new(AtomicBool::new(true)),
            Arc::new(NoopSystemCommandEffects),
        ));

        Self {
            sink,
            audio_source,
            execute_uc,
        }
    }

    fn run(&self) -> Vec<PipelineEvent> {
        {
            let source = self.audio_source.lock().unwrap();
            source.feed_all();
        }

        let pipeline_events = self.sink.events();
        let final_texts: Vec<String> = pipeline_events
            .iter()
            .filter_map(|e| match e {
                PipelineEvent::FinalText { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect();

        for text in &final_texts {
            if let Err(e) = self.execute_uc.execute(text) {
                tracing::error!(error = %e, "execute command failed");
            }
        }

        self.sink.events()
    }
}

// ---------------------------------------------------------------------------
// Integration tests (need vosk feature + models + fixtures)
// ---------------------------------------------------------------------------

#[cfg(feature = "vosk")]
#[test]
#[ignore = "requires Silero VAD model + Vosk model + WAV fixtures"]
fn happy_path_tap() {
    require_models();
    let wav_path = require_fixture("fire.wav");
    let (samples, sr) = read_wav_pcm(&wav_path).expect("read WAV fixture");

    let runner = PipelineRunner::new(samples, sr);
    let events = runner.run();

    let executed: Vec<&PipelineEvent> = events
        .iter()
        .filter(|e| matches!(e, PipelineEvent::CommandExecuted { .. }))
        .collect();

    assert!(
        !executed.is_empty(),
        "expected at least one CommandExecuted event, got: {:?}",
        events
    );

    assert!(
        executed.iter().any(|e| {
            matches!(
                e,
                PipelineEvent::CommandExecuted { schema_id, .. }
                if schema_id == "fire"
            )
        }),
        "expected CommandExecuted {{ schema_id: \"fire\" }}, got: {:?}",
        executed
    );
}

#[cfg(feature = "vosk")]
#[test]
#[ignore = "requires Silero VAD model + Vosk model + WAV fixtures"]
fn multi_phrase() {
    require_models();
    let wav_path = require_fixture("fire_reload.wav");
    let (samples, sr) = read_wav_pcm(&wav_path).expect("read WAV fixture");

    let runner = PipelineRunner::new(samples, sr);
    let events = runner.run();

    let executed_ids: Vec<String> = events
        .iter()
        .filter_map(|e| match e {
            PipelineEvent::CommandExecuted { schema_id, .. } => Some(schema_id.clone()),
            _ => None,
        })
        .collect();

    assert!(
        executed_ids.len() >= 2,
        "expected at least 2 CommandExecuted events, got {:?}",
        executed_ids
    );

    assert!(
        executed_ids.iter().any(|id| id == "fire"),
        "expected 'fire' command, got {:?}",
        executed_ids
    );
    assert!(
        executed_ids.iter().any(|id| id == "reload"),
        "expected 'reload' command, got {:?}",
        executed_ids
    );
}

#[cfg(feature = "vosk")]
#[test]
#[ignore = "requires Silero VAD model + Vosk model"]
fn noise_only() {
    require_models();

    let noise = generate_noise_samples(3000, 16000);
    let runner = PipelineRunner::new(noise, 16000);
    let events = runner.run();

    let has_final_text = events
        .iter()
        .any(|e| matches!(e, PipelineEvent::FinalText { .. }));
    let has_command_executed = events
        .iter()
        .any(|e| matches!(e, PipelineEvent::CommandExecuted { .. }));

    assert!(
        !has_final_text,
        "noise-only audio should not produce FinalText, got: {:?}",
        events
    );
    assert!(
        !has_command_executed,
        "noise-only audio should not produce CommandExecuted, got: {:?}",
        events
    );
}

#[cfg(feature = "vosk")]
#[test]
#[ignore = "requires Silero VAD model + Vosk model + WAV fixtures"]
fn partial_then_final() {
    require_models();
    let wav_path = require_fixture("fire.wav");
    let (samples, sr) = read_wav_pcm(&wav_path).expect("read WAV fixture");

    let runner = PipelineRunner::new(samples, sr);
    let events = runner.run();

    let first_partial_idx = events
        .iter()
        .position(|e| matches!(e, PipelineEvent::PartialText { .. }));
    let first_final_idx = events
        .iter()
        .position(|e| matches!(e, PipelineEvent::FinalText { .. }));

    match (first_partial_idx, first_final_idx) {
        (Some(p_idx), Some(f_idx)) => {
            assert!(
                p_idx < f_idx,
                "PartialText should appear before FinalText, got partial at {} and final at {}",
                p_idx,
                f_idx,
            );
        }
        (None, Some(_)) => {
            tracing::warn!("no PartialText observed before FinalText — short utterance?");
        }
        (_, None) => {
            panic!("expected at least one FinalText event, got: {:?}", events);
        }
    }
}

// ---------------------------------------------------------------------------
// Standalone helper tests (no features / models required)
// ---------------------------------------------------------------------------

#[test]
fn noise_generator_produces_samples() {
    let samples = generate_noise_samples(100, 16000);
    assert_eq!(samples.len(), 1600);
    let non_zero = samples.iter().filter(|&&s| s != 0).count();
    assert!(non_zero > 100, "noise should contain non-zero samples");
}

#[test]
fn silence_generator_produces_zeros() {
    let samples = generate_silence_samples(100, 16000);
    assert_eq!(samples.len(), 1600);
    assert!(samples.iter().all(|&s| s == 0));
}

#[test]
fn wav_roundtrip() {
    let dir = std::env::temp_dir().join("mech-comm-test-wav");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("test_roundtrip.wav");

    let original = generate_noise_samples(500, 16000);
    write_wav(&path, &original, 16000).unwrap();
    let (read_back, sr) = read_wav_pcm(&path).unwrap();

    assert_eq!(sr, 16000);
    assert_eq!(read_back.len(), original.len());
    for (i, (a, b)) in original.iter().zip(read_back.iter()).enumerate() {
        assert_eq!(a, b, "sample mismatch at index {i}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn wav_audio_source_feed_all() {
    let samples = vec![0i16; 512 * 3];
    let source = WavAudioSource::new(samples, 16000, 512);
    assert!(!source.is_listening());

    let collected: Arc<Mutex<Vec<AudioChunk>>> = Arc::new(Mutex::new(Vec::new()));
    let collected_cb = collected.clone();

    let mut source_mut = source;
    source_mut
        .start(Box::new(move |chunk| {
            collected_cb.lock().unwrap().push(chunk);
        }))
        .unwrap();
    assert!(source_mut.is_listening());

    source_mut.feed_all();

    let chunks = collected.lock().unwrap();
    assert_eq!(chunks.len(), 3, "expected 3 chunks of 512 samples");
    for (i, chunk) in chunks.iter().enumerate() {
        assert_eq!(chunk.samples.len(), 512);
        assert_eq!(chunk.sample_rate, 16000);
        assert_eq!(chunk.channels, 1);
        assert_eq!(
            chunk.timestamp_ms,
            i as u64 * 32,
            "timestamp mismatch at chunk {i}"
        );
    }
}
