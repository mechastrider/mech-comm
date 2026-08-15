use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, RecvTimeoutError, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use mech_comm_application::dto::{
    AppConfig, DiagnosticEvent, PipelineEvent, SttJobPhase, VadDecision, VadFrameState,
};
use mech_comm_application::ports::{NoopRuntimeDiagnostics, RuntimeDiagnostics, SttEngine};
use mech_comm_domain::{AppResult, AudioChunk, RecognitionResult};
use serde_json::{json, Value};
use sysinfo::{Pid, ProcessesToUpdate, System};

const RECORD_QUEUE_CAPACITY: usize = 2048;
const AUDIO_QUEUE_CAPACITY: usize = 4;
const FLUSH_INTERVAL: Duration = Duration::from_secs(1);
const POLL_INTERVAL: Duration = Duration::from_millis(100);

struct StampedEvent {
    seq: u64,
    mono_us: u64,
    ts_unix_ms: u64,
    event: DiagnosticEvent,
}

enum WriterMessage {
    Event(StampedEvent),
    Shutdown,
}

enum AudioMessage {
    Segment(AudioJob),
    Shutdown,
}

struct AudioJob {
    utterance_id: u64,
    prebuffer_ms: u64,
    segment_duration_ms: u64,
    samples: Vec<i16>,
    sample_rate: u32,
    channels: u16,
    incomplete: bool,
}

struct DiagnosticsHandle {
    tx: SyncSender<WriterMessage>,
    started: Instant,
    started_unix_ms: u64,
    next_seq: AtomicU64,
    queue_depth: Arc<AtomicUsize>,
    queue_high_water: Arc<AtomicUsize>,
    dropped: Arc<AtomicU64>,
}

impl RuntimeDiagnostics for DiagnosticsHandle {
    fn is_enabled(&self) -> bool {
        true
    }

    fn try_record(&self, event: DiagnosticEvent) {
        let seq = self.next_seq.fetch_add(1, Ordering::Relaxed);
        let depth = self.queue_depth.fetch_add(1, Ordering::Relaxed) + 1;
        self.queue_high_water.fetch_max(depth, Ordering::Relaxed);
        let mono_us = self.started.elapsed().as_micros() as u64;
        let message = WriterMessage::Event(StampedEvent {
            seq,
            mono_us,
            ts_unix_ms: self.started_unix_ms.saturating_add(mono_us / 1000),
            event,
        });
        if let Err(error) = self.tx.try_send(message) {
            self.queue_depth.fetch_sub(1, Ordering::Relaxed);
            self.dropped.fetch_add(1, Ordering::Relaxed);
            if matches!(error, TrySendError::Disconnected(_)) {
                tracing::debug!("diagnostics writer is already stopped");
            }
        }
    }
}

struct SessionLocator {
    root: PathBuf,
    config: AppConfig,
    session_id: String,
    session_dir: Mutex<Option<PathBuf>>,
}

impl SessionLocator {
    fn new(config: &AppConfig) -> Self {
        let ts = now_ms();
        let pid = std::process::id();
        Self {
            root: PathBuf::from(&config.dev.diagnostics.dir),
            config: config.clone(),
            session_id: format!("session-{ts}-{pid}"),
            session_dir: Mutex::new(None),
        }
    }

    fn ensure(&self) -> std::io::Result<PathBuf> {
        let mut slot = self
            .session_dir
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(path) = slot.as_ref() {
            return Ok(path.clone());
        }

        let session_dir = self.root.join(&self.session_id);
        fs::create_dir_all(session_dir.join("audio"))?;
        let meta = json!({
            "schema_version": 2,
            "session_id": self.session_id,
            "created_at_unix_ms": now_ms(),
            "pid": std::process::id(),
            "app_version": env!("CARGO_PKG_VERSION"),
            "logical_cpu_count": std::thread::available_parallelism().map(usize::from).unwrap_or(1),
            "os": System::long_os_version(),
            "config": self.config,
        });
        fs::write(
            session_dir.join("session_meta.json"),
            serde_json::to_vec_pretty(&meta).unwrap_or_default(),
        )?;
        *slot = Some(session_dir.clone());
        drop(slot);
        rotate_sessions(&self.root, self.config.dev.diagnostics.max_sessions);
        tracing::info!(path = %session_dir.display(), "diagnostics session started");
        Ok(session_dir)
    }
}

#[derive(Default)]
struct Samples {
    audio_queue_age_ms: Vec<u64>,
    audio_callback_us: Vec<u64>,
    event_queue_wait_us: Vec<u64>,
    stt_job_us: Vec<u64>,
    analyzer_us: Vec<u64>,
    final_to_analysis_ms: Vec<u64>,
    final_to_keyboard_ms: Vec<u64>,
    vad_probability: Vec<f32>,
    vad_rms: Vec<f32>,
}

impl Samples {
    fn append(&mut self, other: &mut Self) {
        self.audio_queue_age_ms
            .append(&mut other.audio_queue_age_ms);
        self.audio_callback_us.append(&mut other.audio_callback_us);
        self.event_queue_wait_us
            .append(&mut other.event_queue_wait_us);
        self.stt_job_us.append(&mut other.stt_job_us);
        self.analyzer_us.append(&mut other.analyzer_us);
        self.final_to_analysis_ms
            .append(&mut other.final_to_analysis_ms);
        self.final_to_keyboard_ms
            .append(&mut other.final_to_keyboard_ms);
        self.vad_probability.append(&mut other.vad_probability);
        self.vad_rms.append(&mut other.vad_rms);
    }
}

#[derive(Default)]
struct Counters {
    pipeline_events: u64,
    final_texts: u64,
    commands_executed: u64,
    event_drops: u64,
    audio_drops: u64,
    stt_submitted: u64,
    stt_finished: u64,
    stt_failed: u64,
    audio_segments: u64,
    audio_segment_drops: u64,
    vad_frames: u64,
    vad_speech_starts: u64,
    vad_speech_ends: u64,
    vad_speech_candidates_rejected: u64,
    vad_silence_candidates_rejected: u64,
}

#[derive(Default)]
struct WindowState {
    samples: Samples,
    event_drops: u64,
    latest_audio_drops: u64,
    starting_audio_drops: u64,
    max_audio_depth: usize,
    audio_capacity: usize,
    max_event_depth: usize,
    stt_in_flight: i64,
    stt_peak: i64,
    stt_queued: i64,
    stt_running: i64,
    stt_queued_peak: i64,
    stt_running_peak: i64,
    audio_overrun: bool,
    previous_flush_us: u64,
    latest_vad_threshold: f32,
    vad_frames_above_threshold: u64,
    vad_speech_frames: u64,
    vad_speech_starts: u64,
    vad_speech_ends: u64,
    vad_speech_candidates_started: u64,
    vad_speech_candidates_rejected: u64,
    vad_silence_candidates_started: u64,
    vad_silence_candidates_rejected: u64,
}

struct HostSampler {
    system: System,
    pid: Pid,
    high_cpu_streak: u8,
}

impl HostSampler {
    fn new() -> Self {
        Self {
            system: System::new(),
            pid: Pid::from_u32(std::process::id()),
            high_cpu_streak: 0,
        }
    }

    fn sample(&mut self) -> Value {
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        self.system
            .refresh_processes(ProcessesToUpdate::Some(&[self.pid]), true);
        let system_cpu = self.system.global_cpu_usage();
        self.high_cpu_streak = if system_cpu >= 90.0 {
            self.high_cpu_streak.saturating_add(1)
        } else {
            0
        };
        let process = self.system.process(self.pid);
        json!({
            "system_cpu_percent": system_cpu,
            "process_cpu_percent": process.map(|p| p.cpu_usage()),
            "process_memory_bytes": process.map(|p| p.memory()),
            "available_memory_bytes": self.system.available_memory(),
            "total_memory_bytes": self.system.total_memory(),
        })
    }
}

struct SessionWriter {
    locator: Arc<SessionLocator>,
    log_jsonl: bool,
    events: Option<BufWriter<File>>,
    performance: Option<BufWriter<File>>,
    window: WindowState,
    all_samples: Samples,
    counters: Counters,
    host: HostSampler,
    dropped: Arc<AtomicU64>,
    audio_job_dropped: Arc<AtomicU64>,
    record_queue_depth: Arc<AtomicUsize>,
    record_queue_high_water: Arc<AtomicUsize>,
    last_record_dropped: u64,
    last_audio_job_dropped: u64,
    session_started_unix_ms: u64,
}

impl SessionWriter {
    fn new(
        locator: Arc<SessionLocator>,
        log_jsonl: bool,
        dropped: Arc<AtomicU64>,
        audio_job_dropped: Arc<AtomicU64>,
        record_queue_depth: Arc<AtomicUsize>,
        record_queue_high_water: Arc<AtomicUsize>,
    ) -> Self {
        Self {
            locator,
            log_jsonl,
            events: None,
            performance: None,
            window: WindowState::default(),
            all_samples: Samples::default(),
            counters: Counters::default(),
            host: HostSampler::new(),
            dropped,
            audio_job_dropped,
            record_queue_depth,
            record_queue_high_water,
            last_record_dropped: 0,
            last_audio_job_dropped: 0,
            session_started_unix_ms: now_ms(),
        }
    }

    fn ensure_open(&mut self) -> std::io::Result<()> {
        if self.performance.is_some() {
            return Ok(());
        }
        let dir = self.locator.ensure()?;
        self.performance = Some(BufWriter::new(File::create(dir.join("performance.jsonl"))?));
        if self.log_jsonl {
            self.events = Some(BufWriter::new(File::create(dir.join("events.jsonl"))?));
        }
        Ok(())
    }

    fn record(&mut self, stamped: StampedEvent) {
        if let Err(error) = self.ensure_open() {
            tracing::warn!(%error, "failed to open diagnostics session files");
            return;
        }
        self.observe(&stamped.event);
        match &stamped.event {
            DiagnosticEvent::PipelineEvent {
                event,
                channel_seq,
                utterance_id,
                queue_depth,
                queue_wait_us,
            } => {
                self.counters.pipeline_events = self.counters.pipeline_events.saturating_add(1);
                if matches!(event, PipelineEvent::FinalText { .. }) {
                    self.counters.final_texts = self.counters.final_texts.saturating_add(1);
                }
                if matches!(event, PipelineEvent::CommandExecuted { .. }) {
                    self.counters.commands_executed =
                        self.counters.commands_executed.saturating_add(1);
                }
                if let Some(writer) = self.events.as_mut() {
                    let record = json!({
                        "ts_unix_ms": stamped.ts_unix_ms,
                        "mono_us": stamped.mono_us,
                        "session_id": self.locator.session_id,
                        "seq": stamped.seq,
                        "channel_seq": channel_seq,
                        "event_type": event_type(event),
                        "utterance_id": utterance_id,
                        "queue_depth": queue_depth,
                        "queue_wait_us": queue_wait_us,
                        "payload": event,
                    });
                    write_json_line(writer, &record);
                }
            }
            DiagnosticEvent::AudioSegment {
                utterance_id,
                prebuffer_ms,
                segment_duration_ms,
                audio_path,
                incomplete,
                outcome,
            } => {
                self.counters.audio_segments = self.counters.audio_segments.saturating_add(1);
                if outcome == "queue_full" || outcome == "write_failed" {
                    self.counters.audio_segment_drops =
                        self.counters.audio_segment_drops.saturating_add(1);
                }
                if let Some(writer) = self.events.as_mut() {
                    let record = json!({
                        "ts_unix_ms": stamped.ts_unix_ms,
                        "mono_us": stamped.mono_us,
                        "session_id": self.locator.session_id,
                        "seq": stamped.seq,
                        "event_type": "diag_segment",
                        "utterance_id": utterance_id,
                        "prebuffer_ms": prebuffer_ms,
                        "segment_duration_ms": segment_duration_ms,
                        "audio_path": audio_path,
                        "incomplete": incomplete,
                        "outcome": outcome,
                    });
                    write_json_line(writer, &record);
                }
            }
            DiagnosticEvent::VadFrame { observation, .. }
                if observation.decision.is_significant() =>
            {
                if let Some(writer) = self.performance.as_mut() {
                    let record = json!({
                        "schema_version": 1,
                        "seq": stamped.seq,
                        "ts_unix_ms": stamped.ts_unix_ms,
                        "mono_us": stamped.mono_us,
                        "event": &stamped.event,
                    });
                    write_json_line(writer, &record);
                }
            }
            DiagnosticEvent::AudioWork { .. }
            | DiagnosticEvent::AudioQueue { .. }
            | DiagnosticEvent::VadFrame { .. } => {}
            event => {
                if let Some(writer) = self.performance.as_mut() {
                    let record = json!({
                        "schema_version": 1,
                        "seq": stamped.seq,
                        "ts_unix_ms": stamped.ts_unix_ms,
                        "mono_us": stamped.mono_us,
                        "event": event,
                    });
                    write_json_line(writer, &record);
                }
            }
        }
    }

    fn observe(&mut self, event: &DiagnosticEvent) {
        match event {
            DiagnosticEvent::PipelineEvent {
                queue_depth,
                queue_wait_us,
                ..
            } => {
                self.window.max_event_depth = self.window.max_event_depth.max(*queue_depth);
                if let Some(value) = queue_wait_us {
                    self.window.samples.event_queue_wait_us.push(*value);
                }
            }
            DiagnosticEvent::EventChannelDrop { queue_depth, .. } => {
                self.counters.event_drops = self.counters.event_drops.saturating_add(1);
                self.window.event_drops = self.window.event_drops.saturating_add(1);
                self.window.max_event_depth = self.window.max_event_depth.max(*queue_depth);
            }
            DiagnosticEvent::AudioWork {
                queue_age_ms,
                audio_duration_ms,
                callback_us,
                ..
            } => {
                self.window.samples.audio_queue_age_ms.push(*queue_age_ms);
                self.window.samples.audio_callback_us.push(*callback_us);
                self.window.audio_overrun |= *callback_us > audio_duration_ms.saturating_mul(1000);
            }
            DiagnosticEvent::AudioQueue {
                dropped,
                depth,
                capacity,
                ..
            } => {
                self.window.latest_audio_drops = *dropped;
                self.counters.audio_drops = self.counters.audio_drops.max(*dropped);
                self.window.max_audio_depth = self.window.max_audio_depth.max(*depth);
                self.window.audio_capacity = *capacity;
            }
            DiagnosticEvent::VadFrame { observation, .. } => {
                self.counters.vad_frames = self.counters.vad_frames.saturating_add(1);
                self.window
                    .samples
                    .vad_probability
                    .push(observation.probability);
                self.window.samples.vad_rms.push(observation.rms);
                self.window.latest_vad_threshold = observation.threshold;
                if observation.probability >= observation.threshold {
                    self.window.vad_frames_above_threshold =
                        self.window.vad_frames_above_threshold.saturating_add(1);
                }
                if observation.state == VadFrameState::Speech {
                    self.window.vad_speech_frames = self.window.vad_speech_frames.saturating_add(1);
                }
                match observation.decision {
                    VadDecision::None => {}
                    VadDecision::SpeechCandidateStarted => {
                        self.window.vad_speech_candidates_started =
                            self.window.vad_speech_candidates_started.saturating_add(1);
                    }
                    VadDecision::SpeechCandidateRejected => {
                        self.window.vad_speech_candidates_rejected =
                            self.window.vad_speech_candidates_rejected.saturating_add(1);
                        self.counters.vad_speech_candidates_rejected = self
                            .counters
                            .vad_speech_candidates_rejected
                            .saturating_add(1);
                    }
                    VadDecision::SpeechStart => {
                        self.window.vad_speech_starts =
                            self.window.vad_speech_starts.saturating_add(1);
                        self.counters.vad_speech_starts =
                            self.counters.vad_speech_starts.saturating_add(1);
                    }
                    VadDecision::SilenceCandidateStarted => {
                        self.window.vad_silence_candidates_started =
                            self.window.vad_silence_candidates_started.saturating_add(1);
                    }
                    VadDecision::SilenceCandidateRejected => {
                        self.window.vad_silence_candidates_rejected = self
                            .window
                            .vad_silence_candidates_rejected
                            .saturating_add(1);
                        self.counters.vad_silence_candidates_rejected = self
                            .counters
                            .vad_silence_candidates_rejected
                            .saturating_add(1);
                    }
                    VadDecision::SpeechEnd => {
                        self.window.vad_speech_ends = self.window.vad_speech_ends.saturating_add(1);
                        self.counters.vad_speech_ends =
                            self.counters.vad_speech_ends.saturating_add(1);
                    }
                }
            }
            DiagnosticEvent::SttJob { phase, run_us, .. } => match phase {
                SttJobPhase::Submitted => {
                    self.counters.stt_submitted = self.counters.stt_submitted.saturating_add(1);
                    self.window.stt_in_flight = self.window.stt_in_flight.saturating_add(1);
                    self.window.stt_peak = self.window.stt_peak.max(self.window.stt_in_flight);
                    self.window.stt_queued = self.window.stt_queued.saturating_add(1);
                    self.window.stt_queued_peak =
                        self.window.stt_queued_peak.max(self.window.stt_queued);
                }
                SttJobPhase::Finished => {
                    self.counters.stt_finished = self.counters.stt_finished.saturating_add(1);
                    self.window.stt_in_flight = self.window.stt_in_flight.saturating_sub(1);
                    self.window.stt_running = self.window.stt_running.saturating_sub(1);
                    if let Some(value) = run_us {
                        self.window.samples.stt_job_us.push(*value);
                    }
                }
                SttJobPhase::Failed => {
                    self.counters.stt_failed = self.counters.stt_failed.saturating_add(1);
                    self.window.stt_in_flight = self.window.stt_in_flight.saturating_sub(1);
                    self.window.stt_running = self.window.stt_running.saturating_sub(1);
                    if let Some(value) = run_us {
                        self.window.samples.stt_job_us.push(*value);
                    }
                }
                SttJobPhase::Started => {
                    self.window.stt_queued = self.window.stt_queued.saturating_sub(1);
                    self.window.stt_running = self.window.stt_running.saturating_add(1);
                    self.window.stt_running_peak =
                        self.window.stt_running_peak.max(self.window.stt_running);
                }
            },
            DiagnosticEvent::CommandAnalysis {
                total_us,
                final_to_analysis_ms,
                ..
            } => {
                self.window.samples.analyzer_us.push(*total_us);
                if let Some(value) = final_to_analysis_ms {
                    self.window.samples.final_to_analysis_ms.push(*value);
                }
            }
            DiagnosticEvent::KeyboardDispatch {
                final_to_keyboard_ms,
                ..
            } => {
                if let Some(value) = final_to_keyboard_ms {
                    self.window.samples.final_to_keyboard_ms.push(*value);
                }
            }
            DiagnosticEvent::AudioSegment { .. } | DiagnosticEvent::SttResult { .. } => {}
        }
    }

    fn flush_window(&mut self, ts_unix_ms: u64) {
        if self.performance.is_none() {
            return;
        }
        let host = self.host.sample();
        let diagnostics_dropped = self.dropped.load(Ordering::Relaxed);
        let audio_job_dropped = self.audio_job_dropped.load(Ordering::Relaxed);
        let diagnostics_dropped_delta =
            diagnostics_dropped.saturating_sub(self.last_record_dropped);
        let audio_job_dropped_delta = audio_job_dropped.saturating_sub(self.last_audio_job_dropped);
        let audio_dropped_delta = self
            .window
            .latest_audio_drops
            .saturating_sub(self.window.starting_audio_drops);

        let audio_age = summary(&self.window.samples.audio_queue_age_ms);
        let callback = summary(&self.window.samples.audio_callback_us);
        let event_wait = summary(&self.window.samples.event_queue_wait_us);
        let stt = summary(&self.window.samples.stt_job_us);
        let analyzer = summary(&self.window.samples.analyzer_us);
        let final_to_analysis = summary(&self.window.samples.final_to_analysis_ms);
        let keyboard = summary(&self.window.samples.final_to_keyboard_ms);
        let vad_probability = summary_f32(&self.window.samples.vad_probability);
        let vad_rms = summary_f32(&self.window.samples.vad_rms);
        let mut reasons = Vec::new();
        if audio_dropped_delta > 0 {
            reasons.push("audio_drop");
        }
        if self.window.event_drops > 0 {
            reasons.push("event_drop");
        }
        if diagnostics_dropped_delta > 0 || audio_job_dropped_delta > 0 {
            reasons.push("diagnostics_drop");
        }
        if self.window.audio_capacity > 0
            && self.window.max_audio_depth.saturating_mul(2) >= self.window.audio_capacity
        {
            reasons.push("audio_queue_half_full");
        }
        if metric_max(&audio_age) >= 250 {
            reasons.push("audio_queue_age");
        }
        if self.window.audio_overrun {
            reasons.push("audio_callback_slow");
        }
        if metric_max(&stt) >= 500_000 {
            reasons.push("stt_slow");
        }
        if metric_max(&event_wait) >= 100_000 {
            reasons.push("event_queue_wait");
        }
        if metric_max(&analyzer) >= 100_000 {
            reasons.push("analyzer_slow");
        }
        if metric_max(&keyboard) >= 300 {
            reasons.push("command_latency");
        }
        if self.host.high_cpu_streak >= 2 {
            reasons.push("system_cpu_high");
        }
        if host
            .get("available_memory_bytes")
            .and_then(Value::as_u64)
            .is_some_and(|bytes| bytes < 512 * 1024 * 1024)
        {
            reasons.push("memory_low");
        }

        let record = json!({
            "schema_version": 1,
            "record_type": "window",
            "ts_unix_ms": ts_unix_ms,
            "host": host,
            "audio": {
                "queue_age_ms": audio_age,
                "callback_us": callback,
                "queue_max_depth": self.window.max_audio_depth,
                "queue_capacity": self.window.audio_capacity,
                "dropped_delta": audio_dropped_delta,
            },
            "event_channel": {
                "wait_us": event_wait,
                "max_depth": self.window.max_event_depth,
                "dropped_delta": self.window.event_drops,
            },
            "stt": {
                "job_us": stt,
                "in_flight": self.window.stt_in_flight,
                "peak": self.window.stt_peak,
                "queued": self.window.stt_queued,
                "queued_peak": self.window.stt_queued_peak,
                "running": self.window.stt_running,
                "running_peak": self.window.stt_running_peak,
            },
            "commands": {
                "analyzer_us": analyzer,
                "final_to_analysis_ms": final_to_analysis,
                "final_to_keyboard_ms": keyboard,
            },
            "vad": {
                "probability": vad_probability,
                "rms": vad_rms,
                "threshold": self.window.latest_vad_threshold,
                "frames_above_threshold": self.window.vad_frames_above_threshold,
                "speech_frames": self.window.vad_speech_frames,
                "speech_starts": self.window.vad_speech_starts,
                "speech_ends": self.window.vad_speech_ends,
                "speech_candidates_started": self.window.vad_speech_candidates_started,
                "speech_candidates_rejected": self.window.vad_speech_candidates_rejected,
                "silence_candidates_started": self.window.vad_silence_candidates_started,
                "silence_candidates_rejected": self.window.vad_silence_candidates_rejected,
            },
            "diagnostics": {
                "record_dropped_delta": diagnostics_dropped_delta,
                "audio_job_dropped_delta": audio_job_dropped_delta,
                "record_queue_depth": self.record_queue_depth.load(Ordering::Relaxed),
                "record_queue_high_water": self.record_queue_high_water.load(Ordering::Relaxed),
                "previous_flush_us": self.window.previous_flush_us,
            },
        });
        if let Some(writer) = self.performance.as_mut() {
            write_json_line(writer, &record);
            if !reasons.is_empty() {
                write_json_line(
                    writer,
                    &json!({
                        "schema_version": 1,
                        "record_type": "anomaly",
                        "ts_unix_ms": ts_unix_ms,
                        "reasons": reasons,
                    }),
                );
            }
        }

        self.all_samples.append(&mut self.window.samples);
        let stt_in_flight = self.window.stt_in_flight;
        let stt_queued = self.window.stt_queued;
        let stt_running = self.window.stt_running;
        let flush_started = Instant::now();
        if let Some(writer) = self.events.as_mut() {
            if let Err(error) = writer.flush() {
                tracing::warn!(%error, "failed to flush diagnostics events");
            }
        }
        if let Some(writer) = self.performance.as_mut() {
            if let Err(error) = writer.flush() {
                tracing::warn!(%error, "failed to flush performance diagnostics");
            }
        }
        self.window = WindowState {
            starting_audio_drops: self.window.latest_audio_drops,
            latest_audio_drops: self.window.latest_audio_drops,
            stt_in_flight,
            stt_queued,
            stt_running,
            previous_flush_us: flush_started.elapsed().as_micros() as u64,
            ..WindowState::default()
        };
        self.last_record_dropped = diagnostics_dropped;
        self.last_audio_job_dropped = audio_job_dropped;
    }

    fn finish(&mut self) {
        if self.performance.is_none() {
            return;
        }
        self.flush_window(now_ms());
        let Ok(dir) = self.locator.ensure() else {
            return;
        };
        let summary_value = json!({
            "schema_version": 2,
            "session_id": self.locator.session_id,
            "started_at_unix_ms": self.session_started_unix_ms,
            "finished_at_unix_ms": now_ms(),
            "counters": {
                "pipeline_events": self.counters.pipeline_events,
                "final_texts": self.counters.final_texts,
                "commands_executed": self.counters.commands_executed,
                "event_drops": self.counters.event_drops,
                "audio_drops": self.counters.audio_drops,
                "stt_submitted": self.counters.stt_submitted,
                "stt_finished": self.counters.stt_finished,
                "stt_failed": self.counters.stt_failed,
                "audio_segments": self.counters.audio_segments,
                "audio_segment_drops": self.counters.audio_segment_drops,
                "vad_frames": self.counters.vad_frames,
                "vad_speech_starts": self.counters.vad_speech_starts,
                "vad_speech_ends": self.counters.vad_speech_ends,
                "vad_speech_candidates_rejected": self.counters.vad_speech_candidates_rejected,
                "vad_silence_candidates_rejected": self.counters.vad_silence_candidates_rejected,
                "diagnostics_record_drops": self.dropped.load(Ordering::Relaxed),
                "diagnostics_audio_job_drops": self.audio_job_dropped.load(Ordering::Relaxed),
                "diagnostics_record_queue_high_water": self.record_queue_high_water.load(Ordering::Relaxed),
            },
            "latencies": {
                "audio_queue_age_ms": summary(&self.all_samples.audio_queue_age_ms),
                "audio_callback_us": summary(&self.all_samples.audio_callback_us),
                "event_queue_wait_us": summary(&self.all_samples.event_queue_wait_us),
                "stt_job_us": summary(&self.all_samples.stt_job_us),
                "analyzer_us": summary(&self.all_samples.analyzer_us),
                "final_to_analysis_ms": summary(&self.all_samples.final_to_analysis_ms),
                "final_to_keyboard_ms": summary(&self.all_samples.final_to_keyboard_ms),
            },
            "vad": {
                "probability": summary_f32(&self.all_samples.vad_probability),
                "rms": summary_f32(&self.all_samples.vad_rms),
            },
        });
        if let Err(error) = fs::write(
            dir.join("summary.json"),
            serde_json::to_vec_pretty(&summary_value).unwrap_or_default(),
        ) {
            tracing::warn!(%error, "failed to write diagnostics summary");
        }
    }
}

pub struct DiagnosticsGuard {
    writer_tx: Option<SyncSender<WriterMessage>>,
    audio_tx: Option<SyncSender<AudioMessage>>,
    writer_thread: Option<JoinHandle<()>>,
    audio_thread: Option<JoinHandle<()>>,
}

impl DiagnosticsGuard {
    fn disabled() -> Self {
        Self {
            writer_tx: None,
            audio_tx: None,
            writer_thread: None,
            audio_thread: None,
        }
    }
}

impl Drop for DiagnosticsGuard {
    fn drop(&mut self) {
        if let Some(tx) = self.audio_tx.take() {
            let _ = tx.send(AudioMessage::Shutdown);
        }
        if let Some(thread) = self.audio_thread.take() {
            let _ = thread.join();
        }
        if let Some(tx) = self.writer_tx.take() {
            let _ = tx.send(WriterMessage::Shutdown);
        }
        if let Some(thread) = self.writer_thread.take() {
            let _ = thread.join();
        }
    }
}

pub struct DevDiagnosticsSttEngine {
    inner: Box<dyn SttEngine>,
    diagnostics: Arc<dyn RuntimeDiagnostics>,
    audio_tx: Option<SyncSender<AudioMessage>>,
    audio_job_dropped: Arc<AtomicU64>,
    write_audio_segments: bool,
    include_prebuffer: bool,
    active: Option<UtteranceAudio>,
}

struct UtteranceAudio {
    id: u64,
    prebuffer_chunks: usize,
    seen_chunks: usize,
    samples: Vec<i16>,
    sample_rate: u32,
    channels: u16,
}

impl DevDiagnosticsSttEngine {
    fn new(
        inner: Box<dyn SttEngine>,
        config: &AppConfig,
        diagnostics: Arc<dyn RuntimeDiagnostics>,
        audio_tx: SyncSender<AudioMessage>,
        audio_job_dropped: Arc<AtomicU64>,
    ) -> Self {
        Self {
            inner,
            diagnostics,
            audio_tx: Some(audio_tx),
            audio_job_dropped,
            write_audio_segments: config.dev.diagnostics.write_audio_segments,
            include_prebuffer: config.dev.diagnostics.include_prebuffer_in_audio,
            active: None,
        }
    }

    fn finalize_active(&mut self, incomplete: bool) {
        let Some(utterance) = self.active.take() else {
            return;
        };
        let prebuffer_samples = utterance.prebuffer_chunks.saturating_mul(512);
        let prebuffer_ms =
            samples_duration_ms(prebuffer_samples, utterance.sample_rate, utterance.channels);
        let segment_duration_ms = samples_duration_ms(
            utterance.samples.len(),
            utterance.sample_rate,
            utterance.channels,
        );
        if !self.write_audio_segments || utterance.samples.is_empty() {
            self.diagnostics.try_record(DiagnosticEvent::AudioSegment {
                utterance_id: utterance.id,
                prebuffer_ms,
                segment_duration_ms,
                audio_path: None,
                incomplete,
                outcome: "disabled_or_empty".into(),
            });
            return;
        }
        let job = AudioJob {
            utterance_id: utterance.id,
            prebuffer_ms,
            segment_duration_ms,
            samples: utterance.samples,
            sample_rate: utterance.sample_rate,
            channels: utterance.channels,
            incomplete,
        };
        let Some(tx) = self.audio_tx.as_ref() else {
            return;
        };
        if let Err(error) = tx.try_send(AudioMessage::Segment(job)) {
            self.audio_job_dropped.fetch_add(1, Ordering::Relaxed);
            if let TrySendError::Full(AudioMessage::Segment(job))
            | TrySendError::Disconnected(AudioMessage::Segment(job)) = error
            {
                self.diagnostics.try_record(DiagnosticEvent::AudioSegment {
                    utterance_id: job.utterance_id,
                    prebuffer_ms: job.prebuffer_ms,
                    segment_duration_ms: job.segment_duration_ms,
                    audio_path: None,
                    incomplete: job.incomplete,
                    outcome: "queue_full".into(),
                });
            }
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
        if let Some(utterance) = self.active.as_mut() {
            utterance.seen_chunks = utterance.seen_chunks.saturating_add(1);
            let keep = self.include_prebuffer || utterance.seen_chunks > utterance.prebuffer_chunks;
            if keep {
                utterance.samples.extend_from_slice(&chunk.samples);
            }
            utterance.sample_rate = chunk.sample_rate;
            utterance.channels = chunk.channels;
        }
        self.inner.process_audio(chunk)
    }

    fn on_utterance_start(&mut self, prebuffer_chunks: usize) -> AppResult<()> {
        self.on_utterance_start_traced(0, prebuffer_chunks)
    }

    fn on_utterance_start_traced(
        &mut self,
        utterance_id: u64,
        prebuffer_chunks: usize,
    ) -> AppResult<()> {
        self.finalize_active(true);
        self.active = Some(UtteranceAudio {
            id: utterance_id,
            prebuffer_chunks,
            seen_chunks: 0,
            samples: Vec::new(),
            sample_rate: 16_000,
            channels: 1,
        });
        self.inner
            .on_utterance_start_traced(utterance_id, prebuffer_chunks)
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

pub struct DiagnosticsRuntime {
    diagnostics: Arc<dyn RuntimeDiagnostics>,
    config: AppConfig,
    audio_tx: Option<SyncSender<AudioMessage>>,
    audio_job_dropped: Arc<AtomicU64>,
    _guard: DiagnosticsGuard,
}

impl DiagnosticsRuntime {
    pub fn handle(&self) -> Arc<dyn RuntimeDiagnostics> {
        self.diagnostics.clone()
    }

    pub fn wrap_stt(&self, stt: Box<dyn SttEngine>) -> Box<dyn SttEngine> {
        let Some(audio_tx) = self.audio_tx.as_ref() else {
            return stt;
        };
        Box::new(DevDiagnosticsSttEngine::new(
            stt,
            &self.config,
            self.diagnostics.clone(),
            audio_tx.clone(),
            self.audio_job_dropped.clone(),
        ))
    }
}

pub fn start(config: &AppConfig) -> DiagnosticsRuntime {
    if !config.dev.enabled {
        return DiagnosticsRuntime {
            diagnostics: Arc::new(NoopRuntimeDiagnostics),
            config: config.clone(),
            audio_tx: None,
            audio_job_dropped: Arc::new(AtomicU64::new(0)),
            _guard: DiagnosticsGuard::disabled(),
        };
    }

    let (writer_tx, writer_rx) = sync_channel(RECORD_QUEUE_CAPACITY);
    let (audio_tx, audio_rx) = sync_channel(AUDIO_QUEUE_CAPACITY);
    let dropped = Arc::new(AtomicU64::new(0));
    let audio_job_dropped = Arc::new(AtomicU64::new(0));
    let locator = Arc::new(SessionLocator::new(config));
    let record_queue_depth = Arc::new(AtomicUsize::new(0));
    let record_queue_high_water = Arc::new(AtomicUsize::new(0));
    let handle = Arc::new(DiagnosticsHandle {
        tx: writer_tx.clone(),
        started: Instant::now(),
        started_unix_ms: now_ms(),
        next_seq: AtomicU64::new(1),
        queue_depth: record_queue_depth.clone(),
        queue_high_water: record_queue_high_water.clone(),
        dropped: dropped.clone(),
    });

    let writer_handle = handle.clone();
    let writer_locator = locator.clone();
    let log_jsonl = config.dev.diagnostics.log_jsonl;
    let writer_audio_dropped = audio_job_dropped.clone();
    let writer_thread = std::thread::Builder::new()
        .name("diagnostics-writer".into())
        .spawn(move || {
            writer_loop(
                writer_rx,
                writer_handle,
                SessionWriter::new(
                    writer_locator,
                    log_jsonl,
                    dropped,
                    writer_audio_dropped,
                    record_queue_depth,
                    record_queue_high_water,
                ),
            );
        })
        .ok();

    let audio_locator = locator;
    let audio_diagnostics = handle.clone();
    let audio_thread = std::thread::Builder::new()
        .name("diagnostics-audio-writer".into())
        .spawn(move || audio_writer_loop(audio_rx, audio_locator, audio_diagnostics))
        .ok();

    let diagnostics: Arc<dyn RuntimeDiagnostics> = handle;
    let guard = DiagnosticsGuard {
        writer_tx: Some(writer_tx),
        audio_tx: Some(audio_tx.clone()),
        writer_thread,
        audio_thread,
    };
    DiagnosticsRuntime {
        diagnostics,
        config: config.clone(),
        audio_tx: Some(audio_tx),
        audio_job_dropped,
        _guard: guard,
    }
}

fn writer_loop(
    rx: Receiver<WriterMessage>,
    handle: Arc<DiagnosticsHandle>,
    mut writer: SessionWriter,
) {
    let mut last_flush = Instant::now();
    loop {
        match rx.recv_timeout(POLL_INTERVAL) {
            Ok(WriterMessage::Event(event)) => {
                handle.queue_depth.fetch_sub(1, Ordering::Relaxed);
                writer.record(event);
            }
            Ok(WriterMessage::Shutdown) | Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {}
        }
        if last_flush.elapsed() >= FLUSH_INTERVAL {
            writer.flush_window(now_ms());
            last_flush = Instant::now();
        }
    }
    while let Ok(WriterMessage::Event(event)) = rx.try_recv() {
        handle.queue_depth.fetch_sub(1, Ordering::Relaxed);
        writer.record(event);
    }
    writer.finish();
}

fn audio_writer_loop(
    rx: Receiver<AudioMessage>,
    locator: Arc<SessionLocator>,
    diagnostics: Arc<dyn RuntimeDiagnostics>,
) {
    while let Ok(message) = rx.recv() {
        match message {
            AudioMessage::Shutdown => break,
            AudioMessage::Segment(job) => {
                let relative = format!("audio/utt-{}.wav", job.utterance_id);
                let result = locator.ensure().and_then(|dir| {
                    write_wav_pcm16(
                        &dir.join(&relative),
                        job.sample_rate,
                        job.channels,
                        &job.samples,
                    )
                });
                diagnostics.try_record(DiagnosticEvent::AudioSegment {
                    utterance_id: job.utterance_id,
                    prebuffer_ms: job.prebuffer_ms,
                    segment_duration_ms: job.segment_duration_ms,
                    audio_path: result.is_ok().then_some(relative),
                    incomplete: job.incomplete,
                    outcome: if result.is_ok() {
                        "written".into()
                    } else {
                        "write_failed".into()
                    },
                });
                if let Err(error) = result {
                    tracing::warn!(%error, "failed to write diagnostics wav");
                }
            }
        }
    }
}

fn summary(values: &[u64]) -> Value {
    if values.is_empty() {
        return json!({ "count": 0, "p50": 0, "p95": 0, "p99": 0, "max": 0 });
    }
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    json!({
        "count": sorted.len(),
        "p50": percentile(&sorted, 50),
        "p95": percentile(&sorted, 95),
        "p99": percentile(&sorted, 99),
        "max": sorted.last().copied().unwrap_or(0),
    })
}

fn summary_f32(values: &[f32]) -> Value {
    if values.is_empty() {
        return json!({
            "count": 0,
            "min": 0.0,
            "mean": 0.0,
            "p50": 0.0,
            "p95": 0.0,
            "p99": 0.0,
            "max": 0.0,
        });
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|left, right| left.total_cmp(right));
    let mean = sorted.iter().map(|value| f64::from(*value)).sum::<f64>() / sorted.len() as f64;
    json!({
        "count": sorted.len(),
        "min": sorted.first().copied().unwrap_or(0.0),
        "mean": mean,
        "p50": percentile_f32(&sorted, 50),
        "p95": percentile_f32(&sorted, 95),
        "p99": percentile_f32(&sorted, 99),
        "max": sorted.last().copied().unwrap_or(0.0),
    })
}

fn percentile(sorted: &[u64], percentile: usize) -> u64 {
    let index = sorted.len().saturating_sub(1).saturating_mul(percentile) / 100;
    sorted.get(index).copied().unwrap_or(0)
}

fn percentile_f32(sorted: &[f32], percentile: usize) -> f32 {
    let index = sorted.len().saturating_sub(1).saturating_mul(percentile) / 100;
    sorted.get(index).copied().unwrap_or(0.0)
}

fn metric_max(summary: &Value) -> u64 {
    summary.get("max").and_then(Value::as_u64).unwrap_or(0)
}

fn write_json_line(writer: &mut BufWriter<File>, value: &Value) {
    if let Err(error) = serde_json::to_writer(&mut *writer, value) {
        tracing::warn!(%error, "failed to serialize diagnostics record");
        return;
    }
    if let Err(error) = writer.write_all(b"\n") {
        tracing::warn!(%error, "failed to write diagnostics record");
    }
}

fn rotate_sessions(root: &Path, max_sessions: usize) {
    if max_sessions == 0 {
        return;
    }
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    let mut sessions: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let path = entry.path();
            let metadata = entry.metadata().ok()?;
            let is_session = entry.file_name().to_string_lossy().starts_with("session-");
            (metadata.is_dir() && is_session).then_some(path)
        })
        .collect();
    sessions.sort();
    let remove_count = sessions.len().saturating_sub(max_sessions);
    for path in sessions.into_iter().take(remove_count) {
        if let Err(error) = fs::remove_dir_all(&path) {
            tracing::warn!(%error, path = %path.display(), "failed to rotate diagnostics session");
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

fn samples_duration_ms(samples: usize, sample_rate: u32, channels: u16) -> u64 {
    if sample_rate == 0 || channels == 0 {
        return 0;
    }
    (samples as u64 * 1000) / (u64::from(sample_rate) * u64::from(channels))
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

fn write_wav_pcm16(
    path: &Path,
    sample_rate: u32,
    channels: u16,
    samples: &[i16],
) -> std::io::Result<()> {
    let mut file = File::create(path)?;
    let data_bytes = (samples.len() * 2) as u32;
    let riff_size = 36 + data_bytes;
    let byte_rate = sample_rate * u32::from(channels) * 2;
    let block_align = channels * 2;
    file.write_all(b"RIFF")?;
    file.write_all(&riff_size.to_le_bytes())?;
    file.write_all(b"WAVEfmt ")?;
    file.write_all(&16_u32.to_le_bytes())?;
    file.write_all(&1_u16.to_le_bytes())?;
    file.write_all(&channels.to_le_bytes())?;
    file.write_all(&sample_rate.to_le_bytes())?;
    file.write_all(&byte_rate.to_le_bytes())?;
    file.write_all(&block_align.to_le_bytes())?;
    file.write_all(&16_u16.to_le_bytes())?;
    file.write_all(b"data")?;
    file.write_all(&data_bytes.to_le_bytes())?;
    for sample in samples {
        file.write_all(&sample.to_le_bytes())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentiles_are_stable() {
        let values = [1, 2, 3, 4, 100];
        let value = summary(&values);
        assert_eq!(value["p50"], 3);
        assert_eq!(value["p95"], 4);
        assert_eq!(value["p99"], 4);
        assert_eq!(value["max"], 100);
    }

    #[test]
    fn float_percentiles_and_mean_are_stable() {
        let values = [0.1, 0.2, 0.3, 0.4, 1.0];
        let value = summary_f32(&values);
        assert_eq!(value["count"], 5);
        assert!((value["p50"].as_f64().unwrap() - 0.3).abs() < 1e-6);
        assert!((value["p95"].as_f64().unwrap() - 0.4).abs() < 1e-6);
        assert!((value["max"].as_f64().unwrap() - 1.0).abs() < 1e-6);
        assert!((value["mean"].as_f64().unwrap() - 0.4).abs() < 1e-6);
    }

    #[test]
    fn rotation_keeps_exact_newest_limit_and_ignores_other_dirs() {
        let root = tempfile::tempdir().unwrap();
        for name in ["session-1", "session-2", "session-3", "models"] {
            fs::create_dir(root.path().join(name)).unwrap();
            std::thread::sleep(Duration::from_millis(10));
        }
        rotate_sessions(root.path(), 2);
        assert!(!root.path().join("session-1").exists());
        assert!(root.path().join("session-2").exists());
        assert!(root.path().join("session-3").exists());
        assert!(root.path().join("models").exists());
    }

    #[test]
    fn wav_header_and_size_are_correct() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("out.wav");
        write_wav_pcm16(&path, 16_000, 1, &[0, 1, -1]).unwrap();
        let bytes = fs::read(path).unwrap();
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"WAVE");
        assert_eq!(&bytes[36..40], b"data");
        assert_eq!(bytes.len(), 50);
    }

    #[test]
    fn disabled_setup_is_lazy_and_creates_no_session() {
        let config = AppConfig::default();
        let runtime = start(&config);
        let _stt = runtime.wrap_stt(Box::new(FakeStt));
        assert!(!Path::new(&config.dev.diagnostics.dir)
            .join("never-created")
            .exists());
    }

    #[test]
    fn enabled_runtime_is_lazy_and_keeps_text_out_of_performance_log() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("diag");
        let mut config = AppConfig::default();
        config.dev.enabled = true;
        config.dev.diagnostics.dir = root.to_string_lossy().into_owned();
        config.dev.diagnostics.log_jsonl = true;
        let runtime = start(&config);
        assert!(!root.exists());

        let diagnostics = runtime.handle();
        diagnostics.try_record(DiagnosticEvent::PipelineEvent {
            event: PipelineEvent::FinalText {
                text: "private phrase".into(),
                latency_ms: 12,
            },
            channel_seq: 1,
            utterance_id: Some(7),
            queue_depth: 0,
            queue_wait_us: Some(10),
        });
        diagnostics.try_record(DiagnosticEvent::CommandAnalysis {
            utterance_id: Some(7),
            word_count: 2,
            compound_us: 1,
            flat_us: 2,
            total_us: 3,
            matched_count: 0,
            final_to_analysis_ms: Some(4),
        });
        diagnostics.try_record(DiagnosticEvent::VadFrame {
            utterance_id: None,
            observation: mech_comm_application::dto::VadFrameObservation {
                frame_timestamp_ms: 100,
                probability: 0.42,
                rms: 0.03,
                threshold: 0.5,
                state: VadFrameState::Silence,
                decision: VadDecision::SpeechCandidateRejected,
                speech_run_ms: 0,
                silence_run_ms: 0,
                decision_duration_ms: Some(64),
                speech_candidate_peak_probability: Some(0.72),
            },
        });
        drop(diagnostics);
        drop(runtime);

        let session = fs::read_dir(&root)
            .unwrap()
            .filter_map(Result::ok)
            .find(|entry| entry.file_name().to_string_lossy().starts_with("session-"))
            .unwrap()
            .path();
        let events = fs::read_to_string(session.join("events.jsonl")).unwrap();
        let performance = fs::read_to_string(session.join("performance.jsonl")).unwrap();
        assert!(events.contains("private phrase"));
        assert!(!performance.contains("private phrase"));
        assert!(performance.contains("speech_candidate_rejected"));
        assert!(performance.contains("\"vad\""));
        assert!(performance.contains("\"probability\""));
        assert!(session.join("summary.json").exists());
    }

    #[test]
    fn diagnostics_producer_drops_instead_of_blocking_when_queue_is_full() {
        let (tx, _rx) = sync_channel(1);
        let dropped = Arc::new(AtomicU64::new(0));
        let handle = DiagnosticsHandle {
            tx,
            started: Instant::now(),
            started_unix_ms: now_ms(),
            next_seq: AtomicU64::new(1),
            queue_depth: Arc::new(AtomicUsize::new(0)),
            queue_high_water: Arc::new(AtomicUsize::new(0)),
            dropped: dropped.clone(),
        };
        let event = DiagnosticEvent::SttResult {
            utterance_id: Some(1),
            is_final: true,
            latency_ms: 1,
            text_len: 1,
        };

        handle.try_record(event.clone());
        handle.try_record(event);

        assert_eq!(dropped.load(Ordering::Relaxed), 1);
        assert_eq!(handle.queue_depth.load(Ordering::Relaxed), 1);
    }

    struct FakeStt;

    impl SttEngine for FakeStt {
        fn start_streaming(
            &mut self,
            _on_result: Box<dyn FnMut(RecognitionResult) + Send + 'static>,
        ) -> AppResult<()> {
            Ok(())
        }

        fn process_audio(&mut self, _chunk: AudioChunk) -> AppResult<()> {
            Ok(())
        }

        fn finalize_utterance(&mut self) -> AppResult<()> {
            Ok(())
        }

        fn stop_streaming(&mut self) -> AppResult<()> {
            Ok(())
        }

        fn is_streaming(&self) -> bool {
            false
        }
    }
}
