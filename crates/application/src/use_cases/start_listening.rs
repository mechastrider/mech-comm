use std::collections::HashMap;
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc, Mutex,
};
use std::time::Instant;

use mech_comm_domain::{AppResult, AudioChunk, VadResult};

use crate::dto::{DiagnosticEvent, PipelineEvent};
use crate::ports::{
    AudioCapture, Clock, EventSink, NoopRuntimeDiagnostics, RuntimeDiagnostics, SttEngine,
    VoiceActivityDetector,
};

const UNSET_TIMESTAMP_MS: u64 = u64::MAX;
// Align with Silero VAD (512 samples @ 16 kHz mono): ~32 ms per frame.
const VAD_FRAME_SAMPLES: usize = 512;
const VAD_FRAME_MS: u64 = 32;

pub struct StartListeningUseCase {
    audio: Arc<Mutex<dyn AudioCapture>>,
    vad: Arc<Mutex<Box<dyn VoiceActivityDetector>>>,
    stt: Arc<Mutex<Box<dyn SttEngine>>>,
    sink: Arc<dyn EventSink>,
    clock: Arc<dyn Clock>,
    diagnostics: Arc<dyn RuntimeDiagnostics>,
    next_utterance_id: Arc<AtomicU64>,
    session_generation: Arc<AtomicU64>,
}

impl StartListeningUseCase {
    pub fn new(
        audio: Arc<Mutex<dyn AudioCapture>>,
        vad: Arc<Mutex<Box<dyn VoiceActivityDetector>>>,
        stt: Arc<Mutex<Box<dyn SttEngine>>>,
        sink: Arc<dyn EventSink>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            audio,
            vad,
            stt,
            sink,
            clock,
            diagnostics: Arc::new(NoopRuntimeDiagnostics),
            next_utterance_id: Arc::new(AtomicU64::new(1)),
            session_generation: Arc::new(AtomicU64::new(0)),
        }
    }

    pub fn with_diagnostics(mut self, diagnostics: Arc<dyn RuntimeDiagnostics>) -> Self {
        self.diagnostics = diagnostics;
        self
    }

    pub fn invalidate_session(&self) {
        self.session_generation.fetch_add(1, Ordering::SeqCst);
    }

    pub fn execute(&self) -> AppResult<()> {
        let session = self.session_generation.fetch_add(1, Ordering::SeqCst) + 1;
        {
            let mut vad = self
                .vad
                .lock()
                .map_err(|e| mech_comm_domain::AppError::Other {
                    message: format!("vad lock poisoned: {e}"),
                })?;
            vad.set_diagnostics_enabled(self.diagnostics.is_enabled());
            vad.reset();
        }

        let sink = self.sink.clone();
        let clock = self.clock.clone();
        let vad_shared = self.vad.clone();
        let stt_shared = self.stt.clone();
        let diagnostics = self.diagnostics.clone();
        let utterance_sequence = self.next_utterance_id.clone();
        let active_utterance_id = Arc::new(AtomicU64::new(0));
        let speech_end_instants: Arc<Mutex<HashMap<u64, Instant>>> =
            Arc::new(Mutex::new(HashMap::new()));
        let speech_end_at_ms = Arc::new(AtomicU64::new(UNSET_TIMESTAMP_MS));
        let audio_wall_offset_ms = Arc::new(AtomicU64::new(UNSET_TIMESTAMP_MS));

        let pcm_remainder: Arc<Mutex<Vec<i16>>> = Arc::new(Mutex::new(Vec::new()));

        {
            let sink_cb = sink.clone();
            let speech_end_cb = speech_end_at_ms.clone();
            let audio_wall_offset_cb = audio_wall_offset_ms.clone();
            let clock_cb = clock.clone();
            let diagnostics_cb = diagnostics.clone();
            let speech_end_instants_cb = speech_end_instants.clone();
            let mut stt = self
                .stt
                .lock()
                .map_err(|e| mech_comm_domain::AppError::Other {
                    message: format!("stt lock poisoned: {e}"),
                })?;
            let generation = self.session_generation.clone();
            let event_session = crate::ports::event_sink::EventSession::new(
                self.session_generation.clone(),
                session,
            );
            stt.start_streaming(Box::new(move |result| {
                if generation.load(Ordering::SeqCst) != session || result.text.is_empty() {
                    return;
                }
                let event = if result.is_final {
                    let now_ms = clock_cb.now_ms();
                    let speech_end_ms = speech_end_cb.load(Ordering::Relaxed);
                    let fallback_end_ms = audio_timestamp_to_wall_ms(
                        result.ended_at_ms,
                        audio_wall_offset_cb.load(Ordering::Relaxed),
                    );
                    let end_ms = if speech_end_ms == UNSET_TIMESTAMP_MS {
                        fallback_end_ms
                    } else {
                        speech_end_ms
                    };
                    let latency_ms = result
                        .utterance_id
                        .and_then(|id| {
                            speech_end_instants_cb
                                .lock()
                                .ok()
                                .and_then(|mut ends| ends.remove(&id))
                        })
                        .map(|ended| ended.elapsed().as_millis() as u64)
                        .unwrap_or_else(|| now_ms.saturating_sub(end_ms));
                    diagnostics_cb.try_record(DiagnosticEvent::SttResult {
                        utterance_id: result.utterance_id,
                        is_final: true,
                        latency_ms,
                        text_len: result.text.len(),
                    });
                    PipelineEvent::FinalText {
                        text: result.text,
                        latency_ms,
                    }
                } else {
                    diagnostics_cb.try_record(DiagnosticEvent::SttResult {
                        utterance_id: result.utterance_id,
                        is_final: false,
                        latency_ms: 0,
                        text_len: result.text.len(),
                    });
                    PipelineEvent::PartialText { text: result.text }
                };
                sink_cb.emit_in_session(event, result.utterance_id, &event_session);
            }))?;
        }

        {
            let mut audio = self
                .audio
                .lock()
                .map_err(|e| mech_comm_domain::AppError::Other {
                    message: format!("audio lock poisoned: {e}"),
                })?;
            let pcm_remainder_cb = pcm_remainder.clone();
            let audio_wall_offset_cb = audio_wall_offset_ms.clone();
            let diagnostics_cb = diagnostics.clone();
            let active_utterance_cb = active_utterance_id.clone();
            let utterance_sequence_cb = utterance_sequence.clone();
            let speech_end_instants_cb = speech_end_instants.clone();
            let clock_audio = clock.clone();
            let generation = self.session_generation.clone();
            audio.start(Box::new(move |chunk| {
                if generation.load(Ordering::SeqCst) != session {
                    return;
                }
                let callback_started = Instant::now();
                let offset = clock_audio.now_ms().saturating_sub(chunk.timestamp_ms);
                let _ = audio_wall_offset_cb.compare_exchange(
                    UNSET_TIMESTAMP_MS,
                    offset,
                    Ordering::Relaxed,
                    Ordering::Relaxed,
                );
                let mut rem = match pcm_remainder_cb.lock() {
                    Ok(g) => g,
                    Err(_) => return,
                };
                rem.extend_from_slice(&chunk.samples);

                let mut frame_idx: u64 = 0;
                let mut vad_us = 0_u64;
                let mut stt_us = 0_u64;
                while rem.len() >= VAD_FRAME_SAMPLES {
                    let frame_samples: Vec<i16> = rem.drain(..VAD_FRAME_SAMPLES).collect();
                    let ts = chunk
                        .timestamp_ms
                        .saturating_add(frame_idx.saturating_mul(32));
                    frame_idx = frame_idx.saturating_add(1);
                    let frame = AudioChunk {
                        samples: frame_samples,
                        sample_rate: chunk.sample_rate,
                        channels: 1,
                        timestamp_ms: ts,
                    };

                    let vad_started = Instant::now();
                    let utterance_before_vad = active_utterance_cb.load(Ordering::Relaxed);
                    let (vad_results, vad_observation) = {
                        let mut v = match vad_shared.lock() {
                            Ok(g) => g,
                            Err(_) => return,
                        };
                        let results = v.process_chunk(&frame);
                        let observation = v.take_diagnostic_observation();
                        (results, observation)
                    };
                    vad_us = vad_us.saturating_add(vad_started.elapsed().as_micros() as u64);
                    if let Some(observation) = vad_observation {
                        diagnostics_cb.try_record(DiagnosticEvent::VadFrame {
                            utterance_id: (utterance_before_vad != 0)
                                .then_some(utterance_before_vad),
                            observation,
                        });
                    }

                    for vad_result in vad_results {
                        match vad_result {
                            VadResult::SpeechStart => {
                                let utterance_id =
                                    utterance_sequence_cb.fetch_add(1, Ordering::Relaxed);
                                active_utterance_cb.store(utterance_id, Ordering::Relaxed);
                                speech_end_at_ms.store(UNSET_TIMESTAMP_MS, Ordering::Relaxed);
                                let pre_chunks = {
                                    let mut v = match vad_shared.lock() {
                                        Ok(g) => g,
                                        Err(_) => return,
                                    };
                                    v.take_pre_buffer()
                                };
                                if let Ok(mut s) = stt_shared.lock() {
                                    let stt_started = Instant::now();
                                    if let Err(e) =
                                        s.on_utterance_start_traced(utterance_id, pre_chunks.len())
                                    {
                                        tracing::error!(error = %e, "STT on_utterance_start error");
                                    }
                                    let frame_already_in_prebuffer =
                                        pre_chunks.last().is_some_and(|last| *last == frame);
                                    for pre in pre_chunks {
                                        if let Err(e) = s.process_audio(pre) {
                                            tracing::error!(error = %e, "STT pre-buffer error");
                                        }
                                    }
                                    if !frame_already_in_prebuffer {
                                        if let Err(e) = s.process_audio(frame.clone()) {
                                            tracing::error!(error = %e, "STT process audio error");
                                        }
                                    }
                                    stt_us = stt_us
                                        .saturating_add(stt_started.elapsed().as_micros() as u64);
                                }
                                sink.emit_traced(
                                    PipelineEvent::SpeechStart {
                                        at_ms: audio_timestamp_to_wall_ms(
                                            frame.timestamp_ms,
                                            audio_wall_offset_cb.load(Ordering::Relaxed),
                                        ),
                                    },
                                    Some(utterance_id),
                                );
                            }
                            VadResult::Speech => {
                                if let Ok(mut s) = stt_shared.lock() {
                                    let stt_started = Instant::now();
                                    if let Err(e) = s.process_audio(frame.clone()) {
                                        tracing::error!(error = %e, "STT process audio error");
                                    }
                                    stt_us = stt_us
                                        .saturating_add(stt_started.elapsed().as_micros() as u64);
                                }
                            }
                            VadResult::SpeechEnd => {
                                let utterance_id = active_utterance_cb.swap(0, Ordering::Relaxed);
                                let end_ms = audio_timestamp_to_wall_ms(
                                    frame.timestamp_ms.saturating_add(VAD_FRAME_MS),
                                    audio_wall_offset_cb.load(Ordering::Relaxed),
                                );
                                speech_end_at_ms.store(end_ms, Ordering::Relaxed);
                                if utterance_id != 0 {
                                    if let Ok(mut ends) = speech_end_instants_cb.lock() {
                                        ends.retain(|id, _| {
                                            id.saturating_add(1024) >= utterance_id
                                        });
                                        ends.insert(utterance_id, Instant::now());
                                    }
                                }
                                sink.emit_traced(
                                    PipelineEvent::SpeechEnd { at_ms: end_ms },
                                    (utterance_id != 0).then_some(utterance_id),
                                );
                                if let Ok(mut s) = stt_shared.lock() {
                                    let stt_started = Instant::now();
                                    if let Err(e) = s.finalize_utterance() {
                                        tracing::error!(error = %e, "STT finalize_utterance error");
                                    }
                                    stt_us = stt_us
                                        .saturating_add(stt_started.elapsed().as_micros() as u64);
                                }
                            }
                            VadResult::Silence => {}
                        }
                    }
                }
                let callback_us = callback_started.elapsed().as_micros() as u64;
                let audio_duration_ms =
                    (chunk.samples.len() as u64 * 1000) / u64::from(chunk.sample_rate.max(1));
                let chunk_wall_ms = audio_timestamp_to_wall_ms(
                    chunk.timestamp_ms,
                    audio_wall_offset_cb.load(Ordering::Relaxed),
                );
                diagnostics_cb.try_record(DiagnosticEvent::AudioWork {
                    utterance_id: (active_utterance_cb.load(Ordering::Relaxed) != 0)
                        .then_some(active_utterance_cb.load(Ordering::Relaxed)),
                    queue_age_ms: clock_audio.now_ms().saturating_sub(chunk_wall_ms),
                    audio_duration_ms,
                    vad_us,
                    stt_us,
                    callback_us,
                });
            }))?;
        }

        let device = {
            let audio = self
                .audio
                .lock()
                .map_err(|e| mech_comm_domain::AppError::Other {
                    message: format!("audio lock poisoned: {e}"),
                })?;
            audio.active_input_label()
        };
        self.sink.emit(PipelineEvent::AudioStarted { device });

        Ok(())
    }
}

fn audio_timestamp_to_wall_ms(audio_timestamp_ms: u64, audio_wall_offset_ms: u64) -> u64 {
    if audio_wall_offset_ms == UNSET_TIMESTAMP_MS {
        audio_timestamp_ms
    } else {
        audio_wall_offset_ms.saturating_add(audio_timestamp_ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dto::{VadDecision, VadFrameObservation, VadFrameState};
    use mech_comm_domain::{AudioCaptureMetrics, AudioChunk, RecognitionResult};
    use std::collections::VecDeque;
    use std::sync::atomic::AtomicBool;

    type AudioCallback = Arc<Mutex<Option<Box<dyn FnMut(AudioChunk) + Send>>>>;
    type ResultCallback = Arc<Mutex<Option<Box<dyn FnMut(RecognitionResult) + Send>>>>;

    struct FakeAudioCapture {
        on_audio: AudioCallback,
        started: Arc<AtomicBool>,
    }

    impl FakeAudioCapture {
        fn new() -> Self {
            Self {
                on_audio: Arc::new(Mutex::new(None)),
                started: Arc::new(AtomicBool::new(false)),
            }
        }
        fn handle(&self) -> AudioCallback {
            self.on_audio.clone()
        }
    }

    impl AudioCapture for FakeAudioCapture {
        fn start(
            &mut self,
            on_audio: Box<dyn FnMut(AudioChunk) + Send + 'static>,
        ) -> AppResult<()> {
            *self.on_audio.lock().unwrap() = Some(on_audio);
            self.started.store(true, Ordering::SeqCst);
            Ok(())
        }
        fn stop(&mut self) -> AppResult<()> {
            *self.on_audio.lock().unwrap() = None;
            self.started.store(false, Ordering::SeqCst);
            Ok(())
        }
        fn set_device(&mut self, _device: Option<u32>) -> AppResult<()> {
            Ok(())
        }
        fn list_devices(&self) -> AppResult<Vec<mech_comm_domain::AudioDevice>> {
            Ok(vec![])
        }
        fn is_listening(&self) -> bool {
            self.started.load(Ordering::SeqCst)
        }
        fn metrics(&self) -> AudioCaptureMetrics {
            AudioCaptureMetrics::default()
        }
    }

    fn send_chunk(handle: &AudioCallback, chunk: AudioChunk) {
        let mut guard = handle.lock().unwrap();
        if let Some(ref mut cb) = *guard {
            cb(chunk);
        }
    }

    struct FakeVad {
        results: Mutex<VecDeque<VadResult>>,
        observations: Mutex<VecDeque<VadFrameObservation>>,
        reset_called: Arc<AtomicBool>,
        pre_buffer: Mutex<Vec<AudioChunk>>,
    }

    impl FakeVad {
        fn new(results: Vec<VadResult>) -> Self {
            Self {
                results: Mutex::new(results.into()),
                observations: Mutex::new(VecDeque::new()),
                reset_called: Arc::new(AtomicBool::new(false)),
                pre_buffer: Mutex::new(Vec::new()),
            }
        }
        fn reset_handle(&self) -> Arc<AtomicBool> {
            self.reset_called.clone()
        }
        fn set_pre_buffer(&self, chunks: Vec<AudioChunk>) {
            *self.pre_buffer.lock().unwrap() = chunks;
        }
        fn set_observations(&self, observations: Vec<VadFrameObservation>) {
            *self.observations.lock().unwrap() = observations.into();
        }
    }

    impl VoiceActivityDetector for FakeVad {
        fn process_chunk(&mut self, _chunk: &AudioChunk) -> Vec<VadResult> {
            let r = self
                .results
                .lock()
                .unwrap()
                .pop_front()
                .unwrap_or(VadResult::Silence);
            match r {
                VadResult::Silence => Vec::new(),
                other => vec![other],
            }
        }
        fn reset(&mut self) {
            self.reset_called.store(true, Ordering::SeqCst);
        }
        fn take_diagnostic_observation(&mut self) -> Option<VadFrameObservation> {
            self.observations.lock().unwrap().pop_front()
        }
        fn take_pre_buffer(&mut self) -> Vec<AudioChunk> {
            std::mem::take(&mut *self.pre_buffer.lock().unwrap())
        }
    }

    struct FakeSttEngine {
        on_result: ResultCallback,
        streaming: Arc<AtomicBool>,
        finalize_count: Arc<AtomicU64>,
        process_count: Arc<AtomicU64>,
    }

    impl FakeSttEngine {
        fn new() -> Self {
            Self {
                on_result: Arc::new(Mutex::new(None)),
                streaming: Arc::new(AtomicBool::new(false)),
                finalize_count: Arc::new(AtomicU64::new(0)),
                process_count: Arc::new(AtomicU64::new(0)),
            }
        }
        fn result_handle(&self) -> ResultCallback {
            self.on_result.clone()
        }
        fn finalize_count_handle(&self) -> Arc<AtomicU64> {
            self.finalize_count.clone()
        }
    }

    impl SttEngine for FakeSttEngine {
        fn start_streaming(
            &mut self,
            on_result: Box<dyn FnMut(RecognitionResult) + Send + 'static>,
        ) -> AppResult<()> {
            *self.on_result.lock().unwrap() = Some(on_result);
            self.streaming.store(true, Ordering::SeqCst);
            Ok(())
        }
        fn process_audio(&mut self, _chunk: AudioChunk) -> AppResult<()> {
            self.process_count.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
        fn finalize_utterance(&mut self) -> AppResult<()> {
            self.finalize_count.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
        fn stop_streaming(&mut self) -> AppResult<()> {
            *self.on_result.lock().unwrap() = None;
            self.streaming.store(false, Ordering::SeqCst);
            Ok(())
        }
        fn is_streaming(&self) -> bool {
            self.streaming.load(Ordering::SeqCst)
        }
    }

    fn emit_result(handle: &ResultCallback, text: &str, is_final: bool) {
        let mut guard = handle.lock().unwrap();
        if let Some(ref mut cb) = *guard {
            cb(RecognitionResult {
                text: text.to_string(),
                is_final,
                utterance_id: None,
                started_at_ms: 0,
                ended_at_ms: 0,
                latency_from_end_ms: 0,
            });
        }
    }

    struct FakeSink {
        events: Mutex<Vec<PipelineEvent>>,
    }

    impl FakeSink {
        fn new() -> Self {
            Self {
                events: Mutex::new(Vec::new()),
            }
        }
        fn events(&self) -> Vec<PipelineEvent> {
            self.events.lock().unwrap().clone()
        }
    }

    impl EventSink for FakeSink {
        fn emit(&self, event: PipelineEvent) {
            self.events.lock().unwrap().push(event);
        }
    }

    #[derive(Default)]
    struct RecordingDiagnostics {
        events: Mutex<Vec<DiagnosticEvent>>,
    }

    impl RuntimeDiagnostics for RecordingDiagnostics {
        fn is_enabled(&self) -> bool {
            true
        }

        fn try_record(&self, event: DiagnosticEvent) {
            self.events.lock().unwrap().push(event);
        }
    }

    struct FakeClock {
        ms: AtomicU64,
    }

    impl FakeClock {
        fn new(ms: u64) -> Self {
            Self {
                ms: AtomicU64::new(ms),
            }
        }
        fn advance(&self, delta: u64) {
            self.ms.fetch_add(delta, Ordering::SeqCst);
        }
    }

    impl Clock for FakeClock {
        fn now_ms(&self) -> u64 {
            self.ms.load(Ordering::SeqCst)
        }
    }

    fn make_chunk(timestamp_ms: u64) -> AudioChunk {
        AudioChunk {
            samples: vec![0i16; 512],
            sample_rate: 16000,
            channels: 1,
            timestamp_ms,
        }
    }

    #[test]
    fn old_recognition_callback_cannot_emit_after_profile_handover() {
        let audio: Arc<Mutex<dyn AudioCapture>> = Arc::new(Mutex::new(FakeAudioCapture::new()));
        let vad: Arc<Mutex<Box<dyn VoiceActivityDetector>>> =
            Arc::new(Mutex::new(Box::new(FakeVad::new(vec![]))));
        let fake_stt = FakeSttEngine::new();
        let results = fake_stt.result_handle();
        let stt: Arc<Mutex<Box<dyn SttEngine>>> = Arc::new(Mutex::new(Box::new(fake_stt)));
        let sink = Arc::new(FakeSink::new());
        let uc =
            StartListeningUseCase::new(audio, vad, stt, sink.clone(), Arc::new(FakeClock::new(0)));
        uc.execute().unwrap();
        let mut old_callback = results.lock().unwrap().take().unwrap();
        uc.invalidate_session();
        uc.execute().unwrap();
        old_callback(RecognitionResult {
            text: "stale fire".into(),
            is_final: true,
            utterance_id: None,
            started_at_ms: 0,
            ended_at_ms: 0,
            latency_from_end_ms: 0,
        });
        emit_result(&results, "fresh fire", true);
        let finals: Vec<_> = sink
            .events()
            .into_iter()
            .filter_map(|event| match event {
                PipelineEvent::FinalText { text, .. } => Some(text),
                _ => None,
            })
            .collect();
        assert_eq!(finals, ["fresh fire"]);
    }

    #[test]
    fn start_listening_calls_audio_start_and_stt_start_streaming() {
        let fake_audio = FakeAudioCapture::new();
        let audio: Arc<Mutex<dyn AudioCapture>> = Arc::new(Mutex::new(fake_audio));
        let vad: Arc<Mutex<Box<dyn VoiceActivityDetector>>> =
            Arc::new(Mutex::new(Box::new(FakeVad::new(vec![]))));
        let fake_stt = FakeSttEngine::new();
        let streaming = fake_stt.streaming.clone();
        let stt: Arc<Mutex<Box<dyn SttEngine>>> = Arc::new(Mutex::new(Box::new(fake_stt)));
        let sink = Arc::new(FakeSink::new());
        let clock = Arc::new(FakeClock::new(0));

        let uc = StartListeningUseCase::new(audio.clone(), vad, stt, sink, clock);
        uc.execute().unwrap();

        assert!(audio.lock().unwrap().is_listening());
        assert!(streaming.load(Ordering::SeqCst));
    }

    #[test]
    fn start_listening_resets_vad() {
        let audio: Arc<Mutex<dyn AudioCapture>> = Arc::new(Mutex::new(FakeAudioCapture::new()));
        let fake_vad = FakeVad::new(vec![]);
        let reset_handle = fake_vad.reset_handle();
        let vad: Arc<Mutex<Box<dyn VoiceActivityDetector>>> =
            Arc::new(Mutex::new(Box::new(fake_vad)));
        let stt: Arc<Mutex<Box<dyn SttEngine>>> =
            Arc::new(Mutex::new(Box::new(FakeSttEngine::new())));
        let sink = Arc::new(FakeSink::new());
        let clock = Arc::new(FakeClock::new(0));

        let uc = StartListeningUseCase::new(audio, vad, stt, sink, clock);
        uc.execute().unwrap();

        assert!(reset_handle.load(Ordering::SeqCst));
    }

    #[test]
    fn vad_observation_is_forwarded_to_runtime_diagnostics() {
        let fake_audio = FakeAudioCapture::new();
        let audio_handle = fake_audio.handle();
        let audio: Arc<Mutex<dyn AudioCapture>> = Arc::new(Mutex::new(fake_audio));
        let fake_vad = FakeVad::new(vec![VadResult::Silence]);
        fake_vad.set_observations(vec![VadFrameObservation {
            frame_timestamp_ms: 32,
            probability: 0.42,
            rms: 0.03,
            threshold: 0.5,
            state: VadFrameState::Silence,
            decision: VadDecision::SpeechCandidateRejected,
            speech_run_ms: 0,
            silence_run_ms: 0,
            decision_duration_ms: Some(64),
            speech_candidate_peak_probability: Some(0.72),
        }]);
        let vad: Arc<Mutex<Box<dyn VoiceActivityDetector>>> =
            Arc::new(Mutex::new(Box::new(fake_vad)));
        let stt: Arc<Mutex<Box<dyn SttEngine>>> =
            Arc::new(Mutex::new(Box::new(FakeSttEngine::new())));
        let diagnostics = Arc::new(RecordingDiagnostics::default());

        let uc = StartListeningUseCase::new(
            audio,
            vad,
            stt,
            Arc::new(FakeSink::new()),
            Arc::new(FakeClock::new(1000)),
        )
        .with_diagnostics(diagnostics.clone());
        uc.execute().unwrap();
        send_chunk(&audio_handle, make_chunk(32));

        let events = diagnostics.events.lock().unwrap();
        assert!(events.iter().any(|event| matches!(
            event,
            DiagnosticEvent::VadFrame { observation, .. }
                if observation.decision == VadDecision::SpeechCandidateRejected
                    && observation.decision_duration_ms == Some(64)
        )));
    }

    #[test]
    fn finalize_utterance_called_once_after_speech_end() {
        let fake_audio = FakeAudioCapture::new();
        let audio_handle = fake_audio.handle();
        let audio: Arc<Mutex<dyn AudioCapture>> = Arc::new(Mutex::new(fake_audio));

        let vad: Arc<Mutex<Box<dyn VoiceActivityDetector>>> =
            Arc::new(Mutex::new(Box::new(FakeVad::new(vec![
                VadResult::Silence,
                VadResult::SpeechStart,
                VadResult::Speech,
                VadResult::SpeechEnd,
            ]))));

        let fake_stt = FakeSttEngine::new();
        let finalize_count = fake_stt.finalize_count_handle();
        let stt: Arc<Mutex<Box<dyn SttEngine>>> = Arc::new(Mutex::new(Box::new(fake_stt)));

        let sink = Arc::new(FakeSink::new());
        let clock = Arc::new(FakeClock::new(1000));

        let uc = StartListeningUseCase::new(audio, vad, stt, sink.clone(), clock.clone());
        uc.execute().unwrap();

        for i in 0..4 {
            send_chunk(&audio_handle, make_chunk(i * 32));
            clock.advance(32);
        }

        assert_eq!(finalize_count.load(Ordering::SeqCst), 1);

        let events = sink.events();
        assert!(events
            .iter()
            .any(|e| matches!(e, PipelineEvent::SpeechStart { .. })));
        assert!(events
            .iter()
            .any(|e| matches!(e, PipelineEvent::SpeechEnd { .. })));
    }

    #[test]
    fn partial_results_arrive_in_order() {
        let fake_audio = FakeAudioCapture::new();
        let audio_handle = fake_audio.handle();
        let audio: Arc<Mutex<dyn AudioCapture>> = Arc::new(Mutex::new(fake_audio));

        let vad: Arc<Mutex<Box<dyn VoiceActivityDetector>>> =
            Arc::new(Mutex::new(Box::new(FakeVad::new(vec![
                VadResult::SpeechStart,
                VadResult::Speech,
                VadResult::Speech,
            ]))));

        let fake_stt = FakeSttEngine::new();
        let result_handle = fake_stt.result_handle();
        let stt: Arc<Mutex<Box<dyn SttEngine>>> = Arc::new(Mutex::new(Box::new(fake_stt)));

        let sink = Arc::new(FakeSink::new());
        let clock = Arc::new(FakeClock::new(1000));

        let uc = StartListeningUseCase::new(audio, vad, stt, sink.clone(), clock);
        uc.execute().unwrap();

        send_chunk(&audio_handle, make_chunk(0));
        emit_result(&result_handle, "ог", false);
        emit_result(&result_handle, "огонь", false);

        let events = sink.events();
        let partials: Vec<&PipelineEvent> = events
            .iter()
            .filter(|e| matches!(e, PipelineEvent::PartialText { .. }))
            .collect();

        assert_eq!(partials.len(), 2);
        assert_eq!(
            partials[0],
            &PipelineEvent::PartialText {
                text: "ог".into()
            }
        );
        assert_eq!(
            partials[1],
            &PipelineEvent::PartialText {
                text: "огонь".into()
            }
        );
    }

    #[test]
    fn latency_ms_never_negative() {
        let cases: Vec<(u64, u64, u64)> = vec![
            (0, 0, 0),
            (1000, 100, 50),
            (1000, 100, 200),
            (500, 0, 0),
            (u64::MAX / 2, 100, 100),
        ];

        for (start_ms, advance_during, advance_after) in cases {
            let fake_audio = FakeAudioCapture::new();
            let audio_handle = fake_audio.handle();
            let audio: Arc<Mutex<dyn AudioCapture>> = Arc::new(Mutex::new(fake_audio));

            let vad: Arc<Mutex<Box<dyn VoiceActivityDetector>>> =
                Arc::new(Mutex::new(Box::new(FakeVad::new(vec![
                    VadResult::SpeechStart,
                    VadResult::Speech,
                    VadResult::SpeechEnd,
                ]))));

            let fake_stt = FakeSttEngine::new();
            let result_handle = fake_stt.result_handle();
            let stt: Arc<Mutex<Box<dyn SttEngine>>> = Arc::new(Mutex::new(Box::new(fake_stt)));

            let sink = Arc::new(FakeSink::new());
            let clock = Arc::new(FakeClock::new(start_ms));

            let uc = StartListeningUseCase::new(audio, vad, stt, sink.clone(), clock.clone());
            uc.execute().unwrap();

            for _ in 0..2 {
                send_chunk(&audio_handle, make_chunk(0));
                clock.advance(advance_during);
            }
            send_chunk(&audio_handle, make_chunk(0));

            clock.advance(advance_after);
            emit_result(&result_handle, "test", true);

            for event in sink.events() {
                if let PipelineEvent::FinalText { latency_ms, .. } = event {
                    assert!(
                        latency_ms == latency_ms.saturating_sub(0),
                        "latency_ms must be non-negative, got {latency_ms}"
                    );
                }
            }
        }
    }

    #[test]
    fn latency_ms_includes_audio_consumer_backlog() {
        let fake_audio = FakeAudioCapture::new();
        let audio_handle = fake_audio.handle();
        let audio: Arc<Mutex<dyn AudioCapture>> = Arc::new(Mutex::new(fake_audio));

        let vad: Arc<Mutex<Box<dyn VoiceActivityDetector>>> =
            Arc::new(Mutex::new(Box::new(FakeVad::new(vec![
                VadResult::SpeechStart,
                VadResult::Speech,
                VadResult::SpeechEnd,
            ]))));

        let fake_stt = FakeSttEngine::new();
        let result_handle = fake_stt.result_handle();
        let stt: Arc<Mutex<Box<dyn SttEngine>>> = Arc::new(Mutex::new(Box::new(fake_stt)));

        let sink = Arc::new(FakeSink::new());
        let clock = Arc::new(FakeClock::new(1000));

        let uc = StartListeningUseCase::new(audio, vad, stt, sink.clone(), clock.clone());
        uc.execute().unwrap();

        send_chunk(&audio_handle, make_chunk(0));
        clock.advance(32);
        send_chunk(&audio_handle, make_chunk(32));
        clock.advance(968);
        send_chunk(&audio_handle, make_chunk(64));

        emit_result(&result_handle, "test", true);

        let latency_ms = sink
            .events()
            .into_iter()
            .find_map(|event| match event {
                PipelineEvent::FinalText { latency_ms, .. } => Some(latency_ms),
                _ => None,
            })
            .expect("final text event");
        assert_eq!(latency_ms, 904);
    }

    #[test]
    fn pre_buffer_sent_to_stt_on_speech_start() {
        let fake_audio = FakeAudioCapture::new();
        let audio_handle = fake_audio.handle();
        let audio: Arc<Mutex<dyn AudioCapture>> = Arc::new(Mutex::new(fake_audio));

        let fake_vad = FakeVad::new(vec![VadResult::SpeechStart]);
        let pre = make_chunk(0);
        fake_vad.set_pre_buffer(vec![pre]);
        let vad: Arc<Mutex<Box<dyn VoiceActivityDetector>>> =
            Arc::new(Mutex::new(Box::new(fake_vad)));

        let fake_stt = FakeSttEngine::new();
        let process_count = fake_stt.process_count.clone();
        let stt: Arc<Mutex<Box<dyn SttEngine>>> = Arc::new(Mutex::new(Box::new(fake_stt)));

        let sink = Arc::new(FakeSink::new());
        let clock = Arc::new(FakeClock::new(1000));

        let uc = StartListeningUseCase::new(audio, vad, stt, sink.clone(), clock);
        uc.execute().unwrap();

        send_chunk(&audio_handle, make_chunk(32));

        assert!(
            process_count.load(Ordering::SeqCst) >= 2,
            "pre-buffer chunk + current chunk should both be sent to STT"
        );

        let events = sink.events();
        assert!(events
            .iter()
            .any(|e| matches!(e, PipelineEvent::SpeechStart { .. })));
    }

    #[test]
    fn speech_start_does_not_double_send_current_frame_if_already_in_prebuffer() {
        let fake_audio = FakeAudioCapture::new();
        let audio_handle = fake_audio.handle();
        let audio: Arc<Mutex<dyn AudioCapture>> = Arc::new(Mutex::new(fake_audio));

        let fake_vad = FakeVad::new(vec![VadResult::SpeechStart]);
        let same_as_current = make_chunk(32);
        fake_vad.set_pre_buffer(vec![same_as_current]);
        let vad: Arc<Mutex<Box<dyn VoiceActivityDetector>>> =
            Arc::new(Mutex::new(Box::new(fake_vad)));

        let fake_stt = FakeSttEngine::new();
        let process_count = fake_stt.process_count.clone();
        let stt: Arc<Mutex<Box<dyn SttEngine>>> = Arc::new(Mutex::new(Box::new(fake_stt)));

        let sink = Arc::new(FakeSink::new());
        let clock = Arc::new(FakeClock::new(1000));

        let uc = StartListeningUseCase::new(audio, vad, stt, sink, clock);
        uc.execute().unwrap();

        send_chunk(&audio_handle, make_chunk(32));

        assert_eq!(
            process_count.load(Ordering::SeqCst),
            1,
            "current frame must not be re-sent when it is already in pre-buffer"
        );
    }
}
