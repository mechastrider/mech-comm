use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use mech_comm_application::dto::{AppConfig, PipelineEvent};
use mech_comm_application::ports::{EventSink, SttEngine};
use mech_comm_domain::{AppResult, AudioChunk, RecognitionResult};
use serde_json::json;

struct Recorder {
    session_id: String,
    seq: u64,
    log_jsonl: bool,
    writer: Option<BufWriter<File>>,
    audio_dir: PathBuf,
    active_utterance_id: Option<u64>,
    last_utterance_id: Option<u64>,
}

impl Recorder {
    fn new(root: &Path, cfg: &AppConfig) -> Self {
        let pid = std::process::id();
        let ts = now_ms();
        let session_id = format!("session-{ts}-{pid}");
        let session_dir = root.join(&session_id);
        let mut writer = None;
        let mut audio_dir = session_dir.join("audio");
        let log_jsonl = cfg.dev.diagnostics.log_jsonl;

        if let Err(e) = fs::create_dir_all(&session_dir) {
            tracing::warn!(error = %e, path = %session_dir.display(), "failed to create diagnostics session dir");
        } else {
            audio_dir = session_dir.join("audio");
            let _ = fs::create_dir_all(&audio_dir);
            let meta = json!({
                "session_id": session_id,
                "created_at_unix_ms": ts,
                "pid": pid,
                "config": cfg,
            });
            let _ = fs::write(
                session_dir.join("session_meta.json"),
                serde_json::to_vec_pretty(&meta).unwrap_or_default(),
            );
            if log_jsonl {
                match File::create(session_dir.join("events.jsonl")) {
                    Ok(f) => writer = Some(BufWriter::new(f)),
                    Err(e) => tracing::warn!(error = %e, "failed to open events.jsonl"),
                }
            }
        }

        Self {
            session_id,
            seq: 0,
            log_jsonl,
            writer,
            audio_dir,
            active_utterance_id: None,
            last_utterance_id: None,
        }
    }

    fn on_utterance_start(&mut self, utterance_id: u64) {
        self.active_utterance_id = Some(utterance_id);
    }

    fn on_utterance_end(&mut self, utterance_id: u64) {
        self.last_utterance_id = Some(utterance_id);
        self.active_utterance_id = None;
    }

    fn log_event(&mut self, event: &PipelineEvent) {
        if !self.log_jsonl {
            return;
        }
        let utterance_id = match event {
            PipelineEvent::SpeechStart { .. } => self.active_utterance_id,
            PipelineEvent::SpeechEnd { .. } => self.last_utterance_id.or(self.active_utterance_id),
            PipelineEvent::FinalText { .. } => self.last_utterance_id.or(self.active_utterance_id),
            _ => None,
        };
        let record = json!({
            "ts_unix_ms": now_ms(),
            "session_id": self.session_id,
            "seq": self.seq,
            "event_type": event_type(event),
            "utterance_id": utterance_id,
            "payload": event,
        });
        self.seq = self.seq.saturating_add(1);
        if let Some(w) = self.writer.as_mut() {
            if let Ok(line) = serde_json::to_string(&record) {
                if let Err(e) = writeln!(w, "{line}") {
                    tracing::warn!(error = %e, "failed writing events.jsonl");
                }
            }
            let _ = w.flush();
        }
    }

    fn log_segment(
        &mut self,
        utterance_id: u64,
        prebuffer_ms: u64,
        segment_duration_ms: u64,
        audio_path: Option<String>,
        incomplete: bool,
    ) {
        if !self.log_jsonl {
            return;
        }
        let record = json!({
            "ts_unix_ms": now_ms(),
            "session_id": self.session_id,
            "seq": self.seq,
            "event_type": "diag_segment",
            "utterance_id": utterance_id,
            "prebuffer_ms": prebuffer_ms,
            "segment_duration_ms": segment_duration_ms,
            "audio_path": audio_path,
            "incomplete": incomplete,
        });
        self.seq = self.seq.saturating_add(1);
        if let Some(w) = self.writer.as_mut() {
            if let Ok(line) = serde_json::to_string(&record) {
                if let Err(e) = writeln!(w, "{line}") {
                    tracing::warn!(error = %e, "failed writing segment record");
                }
            }
            let _ = w.flush();
        }
    }
}

pub struct DevDiagnosticsSink {
    inner: Arc<dyn EventSink>,
    recorder: Arc<Mutex<Recorder>>,
}

impl DevDiagnosticsSink {
    fn new(inner: Arc<dyn EventSink>, recorder: Arc<Mutex<Recorder>>) -> Arc<Self> {
        Arc::new(Self { inner, recorder })
    }
}

impl EventSink for DevDiagnosticsSink {
    fn emit(&self, event: PipelineEvent) {
        self.inner.emit(event.clone());
        if let Ok(mut r) = self.recorder.lock() {
            r.log_event(&event);
        }
    }
}

struct UtteranceAudio {
    id: u64,
    prebuffer_chunks: usize,
    seen_chunks: usize,
    samples: Vec<i16>,
    sample_rate: u32,
    channels: u16,
}

pub struct DevDiagnosticsSttEngine {
    inner: Box<dyn SttEngine>,
    recorder: Arc<Mutex<Recorder>>,
    write_audio_segments: bool,
    include_prebuffer: bool,
    next_utterance_id: u64,
    active: Option<UtteranceAudio>,
}

impl DevDiagnosticsSttEngine {
    fn new(inner: Box<dyn SttEngine>, cfg: &AppConfig, recorder: Arc<Mutex<Recorder>>) -> Self {
        Self {
            inner,
            recorder,
            write_audio_segments: cfg.dev.diagnostics.write_audio_segments,
            include_prebuffer: cfg.dev.diagnostics.include_prebuffer_in_audio,
            next_utterance_id: 1,
            active: None,
        }
    }

    fn finalize_active(&mut self, incomplete: bool) {
        let Some(utt) = self.active.take() else {
            return;
        };
        let prebuffer_samples = if self.include_prebuffer {
            0usize
        } else {
            let mut count = 0usize;
            let mut seen = 0usize;
            // We stored with filter applied, so prebuffer was already skipped.
            while seen < utt.prebuffer_chunks {
                seen += 1;
                count += 512;
            }
            count
        };
        let prebuffer_ms = if utt.sample_rate == 0 || utt.channels == 0 {
            0
        } else {
            (prebuffer_samples as u64 * 1000) / (utt.sample_rate as u64 * utt.channels as u64)
        };
        let segment_duration_ms = if utt.sample_rate == 0 || utt.channels == 0 {
            0
        } else {
            (utt.samples.len() as u64 * 1000) / (utt.sample_rate as u64 * utt.channels as u64)
        };

        let mut audio_rel = None;
        if self.write_audio_segments && !utt.samples.is_empty() {
            let rel = format!("audio/utt-{}.wav", utt.id);
            if let Ok(r) = self.recorder.lock() {
                let path = r.audio_dir.join(format!("utt-{}.wav", utt.id));
                if let Err(e) = write_wav_pcm16(&path, utt.sample_rate, utt.channels, &utt.samples)
                {
                    tracing::warn!(error = %e, path = %path.display(), "failed to write diagnostics wav");
                } else {
                    audio_rel = Some(rel);
                }
            }
        }
        if let Ok(mut r) = self.recorder.lock() {
            r.on_utterance_end(utt.id);
            r.log_segment(
                utt.id,
                prebuffer_ms,
                segment_duration_ms,
                audio_rel,
                incomplete,
            );
        }
    }
}

impl SttEngine for DevDiagnosticsSttEngine {
    fn start_streaming(
        &mut self,
        on_result: Box<dyn FnMut(RecognitionResult) + Send + 'static>,
    ) -> AppResult<()> {
        self.inner.start_streaming(on_result)
    }

    fn set_command_grammar_phrases(&mut self, phrases: Vec<String>) -> AppResult<()> {
        self.inner.set_command_grammar_phrases(phrases)
    }

    fn process_audio(&mut self, chunk: AudioChunk) -> AppResult<()> {
        if let Some(utt) = self.active.as_mut() {
            utt.seen_chunks = utt.seen_chunks.saturating_add(1);
            let should_keep = self.include_prebuffer || utt.seen_chunks > utt.prebuffer_chunks;
            if should_keep {
                utt.samples.extend_from_slice(&chunk.samples);
            }
        }
        self.inner.process_audio(chunk)
    }

    fn on_utterance_start(&mut self, prebuffer_chunks: usize) -> AppResult<()> {
        self.finalize_active(true);
        let id = self.next_utterance_id;
        self.next_utterance_id = self.next_utterance_id.saturating_add(1);
        self.active = Some(UtteranceAudio {
            id,
            prebuffer_chunks,
            seen_chunks: 0,
            samples: Vec::new(),
            sample_rate: 16000,
            channels: 1,
        });
        if let Ok(mut r) = self.recorder.lock() {
            r.on_utterance_start(id);
        }
        self.inner.on_utterance_start(prebuffer_chunks)
    }

    fn finalize_utterance(&mut self) -> AppResult<()> {
        let result = self.inner.finalize_utterance();
        self.finalize_active(false);
        result
    }

    fn stop_streaming(&mut self) -> AppResult<()> {
        let result = self.inner.stop_streaming();
        self.finalize_active(true);
        result
    }

    fn is_streaming(&self) -> bool {
        self.inner.is_streaming()
    }
}

pub fn setup(
    config: &AppConfig,
    inner_sink: Arc<dyn EventSink>,
    stt: Box<dyn SttEngine>,
) -> (Arc<dyn EventSink>, Box<dyn SttEngine>) {
    if !config.dev.enabled {
        return (inner_sink, stt);
    }
    let root = PathBuf::from(&config.dev.diagnostics.dir);
    rotate_sessions(&root, config.dev.diagnostics.max_sessions);
    let recorder = Arc::new(Mutex::new(Recorder::new(&root, config)));
    let sink: Arc<dyn EventSink> = DevDiagnosticsSink::new(inner_sink, recorder.clone());
    let stt: Box<dyn SttEngine> = Box::new(DevDiagnosticsSttEngine::new(stt, config, recorder));
    (sink, stt)
}

fn rotate_sessions(root: &Path, max_sessions: usize) {
    if max_sessions == 0 {
        return;
    }
    if let Err(e) = fs::create_dir_all(root) {
        tracing::warn!(error = %e, path = %root.display(), "failed to create diagnostics root");
        return;
    }
    let Ok(read_dir) = fs::read_dir(root) else {
        return;
    };
    let mut entries: Vec<(PathBuf, SystemTime)> = read_dir
        .filter_map(Result::ok)
        .filter_map(|e| {
            let path = e.path();
            let meta = e.metadata().ok()?;
            if !meta.is_dir() {
                return None;
            }
            let modified = meta.modified().unwrap_or(UNIX_EPOCH);
            Some((path, modified))
        })
        .collect();
    entries.sort_by_key(|(_, t)| *t);
    if entries.len() <= max_sessions {
        return;
    }
    let remove_count = entries.len().saturating_sub(max_sessions);
    for (path, _) in entries.into_iter().take(remove_count) {
        if let Err(e) = fs::remove_dir_all(&path) {
            tracing::warn!(error = %e, path = %path.display(), "failed to remove old diagnostics session");
        }
    }
}

fn event_type(event: &PipelineEvent) -> &'static str {
    match event {
        PipelineEvent::AudioStarted { .. } => "audio_started",
        PipelineEvent::AudioStopped => "audio_stopped",
        PipelineEvent::SpeechStart { .. } => "speech_start",
        PipelineEvent::SpeechEnd { .. } => "speech_end",
        PipelineEvent::PartialText { .. } => "partial_text",
        PipelineEvent::FinalText { .. } => "final_text",
        PipelineEvent::CommandRecognized { .. } => "command_recognized",
        PipelineEvent::CommandBlocked { .. } => "command_blocked",
        PipelineEvent::CommandExecuted { .. } => "command_executed",
        PipelineEvent::ProfileChanged { .. } => "profile_changed",
        PipelineEvent::Error { .. } => "error",
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn write_wav_pcm16(path: &Path, sample_rate: u32, channels: u16, samples: &[i16]) -> AppResult<()> {
    let mut file = File::create(path).map_err(|e| mech_comm_domain::AppError::Other {
        message: format!("create wav '{}': {e}", path.display()),
    })?;
    let data_bytes = (samples.len() * 2) as u32;
    let riff_size = 36 + data_bytes;
    let byte_rate = sample_rate * channels as u32 * 2;
    let block_align = channels * 2;

    file.write_all(b"RIFF").map_err(io_err)?;
    file.write_all(&riff_size.to_le_bytes()).map_err(io_err)?;
    file.write_all(b"WAVE").map_err(io_err)?;
    file.write_all(b"fmt ").map_err(io_err)?;
    file.write_all(&16u32.to_le_bytes()).map_err(io_err)?;
    file.write_all(&1u16.to_le_bytes()).map_err(io_err)?;
    file.write_all(&channels.to_le_bytes()).map_err(io_err)?;
    file.write_all(&sample_rate.to_le_bytes()).map_err(io_err)?;
    file.write_all(&byte_rate.to_le_bytes()).map_err(io_err)?;
    file.write_all(&block_align.to_le_bytes()).map_err(io_err)?;
    file.write_all(&16u16.to_le_bytes()).map_err(io_err)?;
    file.write_all(b"data").map_err(io_err)?;
    file.write_all(&data_bytes.to_le_bytes()).map_err(io_err)?;
    for s in samples {
        file.write_all(&s.to_le_bytes()).map_err(io_err)?;
    }
    Ok(())
}

fn io_err(e: std::io::Error) -> mech_comm_domain::AppError {
    mech_comm_domain::AppError::Other {
        message: format!("wav io error: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use std::thread::sleep;
    use std::time::Duration;

    fn dir_names(root: &Path) -> BTreeSet<String> {
        fs::read_dir(root)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.metadata().map(|m| m.is_dir()).unwrap_or(false))
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn rotate_keeps_newest_n_and_removes_oldest() {
        const N: usize = 3;
        let dir = tempfile::tempdir().unwrap();
        // Create N + 2 dirs oldest-first; sleep so mtimes are strictly ordered.
        let names = ["d0", "d1", "d2", "d3", "d4"];
        assert_eq!(names.len(), N + 2);
        for name in names {
            fs::create_dir(dir.path().join(name)).unwrap();
            sleep(Duration::from_millis(10));
        }

        rotate_sessions(dir.path(), N);

        let remaining = dir_names(dir.path());
        assert_eq!(remaining.len(), N, "expected exactly N dirs to remain");
        // Newest N are d2, d3, d4; oldest (d0, d1) removed.
        let expected: BTreeSet<String> = ["d2", "d3", "d4"].iter().map(|s| s.to_string()).collect();
        assert_eq!(remaining, expected);
    }

    #[test]
    fn rotate_noop_when_under_limit() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("a")).unwrap();
        fs::create_dir(dir.path().join("b")).unwrap();

        rotate_sessions(dir.path(), 5);

        let remaining = dir_names(dir.path());
        assert_eq!(remaining.len(), 2);
        assert!(remaining.contains("a"));
        assert!(remaining.contains("b"));
    }

    #[test]
    fn rotate_max_zero_is_noop() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["a", "b", "c"] {
            fs::create_dir(dir.path().join(name)).unwrap();
        }

        rotate_sessions(dir.path(), 0);

        assert_eq!(dir_names(dir.path()).len(), 3);
    }

    #[test]
    fn rotate_ignores_files() {
        let dir = tempfile::tempdir().unwrap();
        // Two dirs, oldest-first, plus plain files that must never be removed.
        fs::create_dir(dir.path().join("dir_old")).unwrap();
        sleep(Duration::from_millis(10));
        fs::create_dir(dir.path().join("dir_new")).unwrap();
        fs::write(dir.path().join("file_a.txt"), b"x").unwrap();
        fs::write(dir.path().join("file_b.txt"), b"y").unwrap();

        // max_sessions = 1: only dirs are counted, so one dir is removed.
        rotate_sessions(dir.path(), 1);

        let remaining_dirs = dir_names(dir.path());
        assert_eq!(remaining_dirs.len(), 1);
        assert!(remaining_dirs.contains("dir_new"));
        assert!(!remaining_dirs.contains("dir_old"));
        // Files are untouched.
        assert!(dir.path().join("file_a.txt").exists());
        assert!(dir.path().join("file_b.txt").exists());
    }

    fn read_le_u32(bytes: &[u8], offset: usize) -> u32 {
        u32::from_le_bytes([
            bytes[offset],
            bytes[offset + 1],
            bytes[offset + 2],
            bytes[offset + 3],
        ])
    }

    #[test]
    fn wav_header_and_size_are_correct() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("out.wav");
        let samples: [i16; 5] = [0, 1, -1, 32767, -32768];

        write_wav_pcm16(&path, 16000, 1, &samples).unwrap();

        let bytes = fs::read(&path).unwrap();
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"WAVE");
        assert_eq!(&bytes[12..16], b"fmt ");
        assert_eq!(&bytes[36..40], b"data");

        let data_bytes = read_le_u32(&bytes, 40);
        assert_eq!(data_bytes as usize, samples.len() * 2);

        let riff_size = read_le_u32(&bytes, 4);
        assert_eq!(riff_size, 36 + data_bytes);

        assert_eq!(bytes.len(), 44 + samples.len() * 2);

        for (i, expected) in samples.iter().enumerate() {
            let off = 44 + i * 2;
            let decoded = i16::from_le_bytes([bytes[off], bytes[off + 1]]);
            assert_eq!(decoded, *expected);
        }
    }

    #[test]
    fn wav_empty_samples() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("empty.wav");

        write_wav_pcm16(&path, 16000, 1, &[]).unwrap();

        let bytes = fs::read(&path).unwrap();
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"WAVE");
        assert_eq!(&bytes[12..16], b"fmt ");
        assert_eq!(&bytes[36..40], b"data");
        assert_eq!(read_le_u32(&bytes, 40), 0);
        assert_eq!(read_le_u32(&bytes, 4), 36);
        assert_eq!(bytes.len(), 44);
    }

    #[test]
    fn event_type_maps_a_variant() {
        let event = PipelineEvent::FinalText {
            text: "огонь".into(),
            latency_ms: 120,
        };
        assert_eq!(event_type(&event), "final_text");
    }
}
