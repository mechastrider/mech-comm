use std::collections::VecDeque;
use std::path::Path;

use ort::value::Tensor;
use tracing;

use mech_comm_application::dto::{VadConfig, VadDecision, VadFrameObservation, VadFrameState};
use mech_comm_application::ports::VoiceActivityDetector;
use mech_comm_domain::{AppError, AppResult, AudioChunk, VadResult};

const CHUNK_SIZE: usize = 512;
const TARGET_SAMPLE_RATE: u32 = 16000;
const TARGET_CHANNELS: u16 = 1;
/// Legacy Silero ONNX (separate h/c): `[2, 1, 64]` each.
const LEGACY_LSTM_HIDDEN: usize = 64;
const LEGACY_LSTM_LAYERS: usize = 2;
/// Current `silero_vad.onnx` from snakers4/silero-vad: single `state` tensor `[2, 1, 128]`.
const MODERN_STATE_DIM: usize = 128;
/// ONNX wrapper concatenates this much past audio before each 512-sample chunk (16 kHz).
const MODERN_CONTEXT_16K: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InternalState {
    Silence,
    Speech,
}

struct VadStateMachine {
    state: InternalState,
    threshold: f32,
    min_speech_ms: u32,
    min_silence_ms: u32,
    pre_buffer: VecDeque<AudioChunk>,
    pre_buffer_ms: u32,
    pre_buffer_collected: Vec<AudioChunk>,
    speech_counter_ms: u32,
    silence_counter_ms: u32,
    speech_candidate_peak_probability: f32,
}

struct VadStateUpdate {
    result: VadResult,
    decision: VadDecision,
    decision_duration_ms: Option<u32>,
    speech_candidate_peak_probability: Option<f32>,
}

impl VadStateMachine {
    fn new(threshold: f32, pre_buffer_ms: u32, min_speech_ms: u32, min_silence_ms: u32) -> Self {
        Self {
            state: InternalState::Silence,
            threshold,
            min_speech_ms,
            min_silence_ms,
            pre_buffer: VecDeque::new(),
            pre_buffer_ms,
            pre_buffer_collected: Vec::new(),
            speech_counter_ms: 0,
            silence_counter_ms: 0,
            speech_candidate_peak_probability: 0.0,
        }
    }

    fn update_pre_buffer(&mut self, chunk: &AudioChunk) {
        if self.pre_buffer_ms == 0 {
            return;
        }
        self.pre_buffer.push_back(chunk.clone());

        let mut total_ms: u64 = self
            .pre_buffer
            .iter()
            .map(|c| chunk_duration_ms(c) as u64)
            .sum();

        while total_ms > self.pre_buffer_ms as u64 && self.pre_buffer.len() > 1 {
            if let Some(removed) = self.pre_buffer.pop_front() {
                total_ms -= chunk_duration_ms(&removed) as u64;
            }
        }
    }

    fn process(&mut self, probability: f32, chunk: &AudioChunk) -> VadStateUpdate {
        let is_speech = probability >= self.threshold;
        let chunk_ms = chunk_duration_ms(chunk);

        match self.state {
            InternalState::Silence => {
                if is_speech {
                    let candidate_started = self.speech_counter_ms == 0;
                    self.speech_counter_ms = self.speech_counter_ms.saturating_add(chunk_ms);
                    self.speech_candidate_peak_probability =
                        self.speech_candidate_peak_probability.max(probability);
                    if self.speech_counter_ms >= self.min_speech_ms {
                        let duration_ms = self.speech_counter_ms;
                        let peak_probability = self.speech_candidate_peak_probability;
                        self.state = InternalState::Speech;
                        self.speech_counter_ms = 0;
                        self.silence_counter_ms = 0;
                        self.speech_candidate_peak_probability = 0.0;
                        self.pre_buffer_collected = self.pre_buffer.drain(..).collect();
                        return VadStateUpdate {
                            result: VadResult::SpeechStart,
                            decision: VadDecision::SpeechStart,
                            decision_duration_ms: Some(duration_ms),
                            speech_candidate_peak_probability: Some(peak_probability),
                        };
                    }
                    return VadStateUpdate {
                        result: VadResult::Silence,
                        decision: if candidate_started {
                            VadDecision::SpeechCandidateStarted
                        } else {
                            VadDecision::None
                        },
                        decision_duration_ms: candidate_started.then_some(self.speech_counter_ms),
                        speech_candidate_peak_probability: candidate_started
                            .then_some(self.speech_candidate_peak_probability),
                    };
                } else {
                    let rejected_duration_ms = self.speech_counter_ms;
                    let peak_probability = self.speech_candidate_peak_probability;
                    self.speech_counter_ms = 0;
                    self.speech_candidate_peak_probability = 0.0;
                    if rejected_duration_ms > 0 {
                        return VadStateUpdate {
                            result: VadResult::Silence,
                            decision: VadDecision::SpeechCandidateRejected,
                            decision_duration_ms: Some(rejected_duration_ms),
                            speech_candidate_peak_probability: Some(peak_probability),
                        };
                    }
                }
                VadStateUpdate {
                    result: VadResult::Silence,
                    decision: VadDecision::None,
                    decision_duration_ms: None,
                    speech_candidate_peak_probability: None,
                }
            }
            InternalState::Speech => {
                if !is_speech {
                    let candidate_started = self.silence_counter_ms == 0;
                    self.silence_counter_ms = self.silence_counter_ms.saturating_add(chunk_ms);
                    if self.silence_counter_ms >= self.min_silence_ms {
                        let duration_ms = self.silence_counter_ms;
                        self.state = InternalState::Silence;
                        self.speech_counter_ms = 0;
                        self.silence_counter_ms = 0;
                        return VadStateUpdate {
                            result: VadResult::SpeechEnd,
                            decision: VadDecision::SpeechEnd,
                            decision_duration_ms: Some(duration_ms),
                            speech_candidate_peak_probability: None,
                        };
                    }
                    return VadStateUpdate {
                        result: VadResult::Speech,
                        decision: if candidate_started {
                            VadDecision::SilenceCandidateStarted
                        } else {
                            VadDecision::None
                        },
                        decision_duration_ms: candidate_started.then_some(self.silence_counter_ms),
                        speech_candidate_peak_probability: None,
                    };
                } else {
                    let rejected_duration_ms = self.silence_counter_ms;
                    self.silence_counter_ms = 0;
                    if rejected_duration_ms > 0 {
                        return VadStateUpdate {
                            result: VadResult::Speech,
                            decision: VadDecision::SilenceCandidateRejected,
                            decision_duration_ms: Some(rejected_duration_ms),
                            speech_candidate_peak_probability: None,
                        };
                    }
                }
                VadStateUpdate {
                    result: VadResult::Speech,
                    decision: VadDecision::None,
                    decision_duration_ms: None,
                    speech_candidate_peak_probability: None,
                }
            }
        }
    }

    fn take_pre_buffer(&mut self) -> Vec<AudioChunk> {
        std::mem::take(&mut self.pre_buffer_collected)
    }

    fn reset(&mut self) {
        self.state = InternalState::Silence;
        self.pre_buffer.clear();
        self.pre_buffer_collected.clear();
        self.speech_counter_ms = 0;
        self.silence_counter_ms = 0;
        self.speech_candidate_peak_probability = 0.0;
    }
}

enum SileroOnnxVariant {
    /// Current upstream `silero_vad.onnx`: inputs `input`, `state`, `sr`; 512-sample chunks with 64-sample context.
    ModernV5 { state: Vec<f32>, context: Vec<f32> },
    /// Older export: four inputs including separate `h` and `c` (positional order must match the model).
    LegacyV4 { h: Vec<f32>, c: Vec<f32> },
}

struct SileroSession {
    session: ort::session::Session,
    variant: SileroOnnxVariant,
}

impl SileroSession {
    fn new(model_path: &Path) -> AppResult<Self> {
        let session = ort::session::Session::builder()
            .and_then(|mut b| b.commit_from_file(model_path))
            .map_err(|e| AppError::Vad {
                msg: format!("failed to load ONNX model '{}': {e}", model_path.display()),
            })?;

        let input_count = session.inputs().len();
        let variant = match input_count {
            3 => {
                tracing::info!(
                    path = %model_path.display(),
                    inputs = input_count,
                    "Silero VAD model loaded (3-input / state tensor API)"
                );
                SileroOnnxVariant::ModernV5 {
                    #[allow(clippy::identity_op)]
                    state: vec![0.0; LEGACY_LSTM_LAYERS * 1 * MODERN_STATE_DIM],
                    context: vec![0.0; MODERN_CONTEXT_16K],
                }
            }
            4 => {
                tracing::info!(
                    path = %model_path.display(),
                    inputs = input_count,
                    "Silero VAD model loaded (4-input h/c API)"
                );
                SileroOnnxVariant::LegacyV4 {
                    #[allow(clippy::identity_op)]
                    h: vec![0.0; LEGACY_LSTM_LAYERS * 1 * LEGACY_LSTM_HIDDEN],
                    #[allow(clippy::identity_op)]
                    c: vec![0.0; LEGACY_LSTM_LAYERS * 1 * LEGACY_LSTM_HIDDEN],
                }
            }
            n => {
                return Err(AppError::Vad {
                    msg: format!("unsupported Silero ONNX graph: expected 3 or 4 inputs, got {n}"),
                });
            }
        };

        Ok(Self { session, variant })
    }

    fn predict(&mut self, samples: &[f32]) -> AppResult<f32> {
        match &mut self.variant {
            SileroOnnxVariant::ModernV5 { state, context } => {
                let mut window = Vec::with_capacity(MODERN_CONTEXT_16K + samples.len());
                window.extend_from_slice(context);
                window.extend_from_slice(samples);

                let input =
                    Tensor::from_array(([1usize, window.len()], window.clone().into_boxed_slice()))
                        .map_err(|e| AppError::Vad {
                            msg: format!("input tensor: {e}"),
                        })?;
                let state_tensor = Tensor::from_array((
                    [LEGACY_LSTM_LAYERS, 1, MODERN_STATE_DIM],
                    state.clone().into_boxed_slice(),
                ))
                .map_err(|e| AppError::Vad {
                    msg: format!("state tensor: {e}"),
                })?;
                let sr = Tensor::from_array((
                    [1usize],
                    vec![TARGET_SAMPLE_RATE as i64].into_boxed_slice(),
                ))
                .map_err(|e| AppError::Vad {
                    msg: format!("sr tensor: {e}"),
                })?;

                let outputs = self
                    .session
                    .run(ort::inputs! {
                        "input" => input,
                        "state" => state_tensor,
                        "sr" => sr,
                    })
                    .map_err(|e| AppError::Vad {
                        msg: format!("inference: {e}"),
                    })?;

                let (_, prob_data) =
                    outputs[0]
                        .try_extract_tensor::<f32>()
                        .map_err(|e| AppError::Vad {
                            msg: format!("output extract: {e}"),
                        })?;
                let prob = prob_data[0];

                let (_, new_state) =
                    outputs[1]
                        .try_extract_tensor::<f32>()
                        .map_err(|e| AppError::Vad {
                            msg: format!("state output extract: {e}"),
                        })?;
                *state = new_state.to_vec();

                context.clear();
                let start = window.len().saturating_sub(MODERN_CONTEXT_16K);
                context.extend_from_slice(&window[start..]);

                Ok(prob)
            }
            SileroOnnxVariant::LegacyV4 { h, c } => {
                let input = Tensor::from_array((
                    [1usize, samples.len()],
                    samples.to_vec().into_boxed_slice(),
                ))
                .map_err(|e| AppError::Vad {
                    msg: format!("input tensor: {e}"),
                })?;
                let sr = Tensor::from_array((
                    [1usize],
                    vec![TARGET_SAMPLE_RATE as i64].into_boxed_slice(),
                ))
                .map_err(|e| AppError::Vad {
                    msg: format!("sr tensor: {e}"),
                })?;
                let h_tensor = Tensor::from_array((
                    [LEGACY_LSTM_LAYERS, 1, LEGACY_LSTM_HIDDEN],
                    h.clone().into_boxed_slice(),
                ))
                .map_err(|e| AppError::Vad {
                    msg: format!("h tensor: {e}"),
                })?;
                let c_tensor = Tensor::from_array((
                    [LEGACY_LSTM_LAYERS, 1, LEGACY_LSTM_HIDDEN],
                    c.clone().into_boxed_slice(),
                ))
                .map_err(|e| AppError::Vad {
                    msg: format!("c tensor: {e}"),
                })?;

                let outputs = self
                    .session
                    .run(ort::inputs![input, sr, h_tensor, c_tensor])
                    .map_err(|e| AppError::Vad {
                        msg: format!("inference: {e}"),
                    })?;

                let (_, prob_data) =
                    outputs[0]
                        .try_extract_tensor::<f32>()
                        .map_err(|e| AppError::Vad {
                            msg: format!("output extract: {e}"),
                        })?;
                let prob = prob_data[0];

                let (_, h_data) =
                    outputs[1]
                        .try_extract_tensor::<f32>()
                        .map_err(|e| AppError::Vad {
                            msg: format!("h extract: {e}"),
                        })?;
                let (_, c_data) =
                    outputs[2]
                        .try_extract_tensor::<f32>()
                        .map_err(|e| AppError::Vad {
                            msg: format!("c extract: {e}"),
                        })?;

                *h = h_data.to_vec();
                *c = c_data.to_vec();

                Ok(prob)
            }
        }
    }

    fn reset(&mut self) {
        match &mut self.variant {
            SileroOnnxVariant::ModernV5 { state, context } => {
                #[allow(clippy::identity_op)]
                let new_state: Vec<f32> = vec![0.0; LEGACY_LSTM_LAYERS * 1 * MODERN_STATE_DIM];
                *state = new_state;
                *context = vec![0.0; MODERN_CONTEXT_16K];
            }
            SileroOnnxVariant::LegacyV4 { h, c } => {
                #[allow(clippy::identity_op)]
                let new_h: Vec<f32> = vec![0.0; LEGACY_LSTM_LAYERS * 1 * LEGACY_LSTM_HIDDEN];
                #[allow(clippy::identity_op)]
                let new_c: Vec<f32> = vec![0.0; LEGACY_LSTM_LAYERS * 1 * LEGACY_LSTM_HIDDEN];
                *h = new_h;
                *c = new_c;
            }
        }
    }
}

pub struct SileroVad {
    model: SileroSession,
    sm: VadStateMachine,
    sample_buffer: Vec<f32>,
    last_observation: Option<VadFrameObservation>,
    diagnostics_enabled: bool,
}

impl SileroVad {
    pub fn new(config: &VadConfig) -> AppResult<Self> {
        let model_path = config.model_path.as_deref().ok_or_else(|| AppError::Vad {
            msg: "VAD model path not configured".into(),
        })?;
        let path = Path::new(model_path);
        if !path.exists() {
            return Err(AppError::Vad {
                msg: format!("VAD model file not found: {}", path.display()),
            });
        }

        let model = SileroSession::new(path)?;
        let sm = VadStateMachine::new(
            config.threshold,
            config.pre_buffer_ms,
            config.min_speech_ms,
            config.min_silence_ms,
        );

        Ok(Self {
            model,
            sm,
            sample_buffer: Vec::with_capacity(CHUNK_SIZE * 2),
            last_observation: None,
            diagnostics_enabled: false,
        })
    }

    pub fn take_pre_buffer(&mut self) -> Vec<AudioChunk> {
        self.sm.take_pre_buffer()
    }

    fn validate_chunk(chunk: &AudioChunk) -> AppResult<()> {
        if chunk.sample_rate != TARGET_SAMPLE_RATE {
            return Err(AppError::InvalidArgument {
                message: format!(
                    "Silero expects {}Hz, got {}Hz",
                    TARGET_SAMPLE_RATE, chunk.sample_rate
                ),
            });
        }
        if chunk.channels != TARGET_CHANNELS {
            return Err(AppError::InvalidArgument {
                message: format!(
                    "Silero expects {}ch, got {}ch",
                    TARGET_CHANNELS, chunk.channels
                ),
            });
        }
        Ok(())
    }

    fn i16_to_f32(samples: &[i16]) -> Vec<f32> {
        samples.iter().map(|&s| s as f32 / 32768.0).collect()
    }
}

impl VoiceActivityDetector for SileroVad {
    fn process_chunk(&mut self, chunk: &AudioChunk) -> Vec<VadResult> {
        self.last_observation = None;
        if let Err(e) = Self::validate_chunk(chunk) {
            tracing::warn!(error = %e, "invalid chunk for Silero VAD");
            return Vec::new();
        }

        self.sm.update_pre_buffer(chunk);

        let f32_samples = Self::i16_to_f32(&chunk.samples);
        self.sample_buffer.extend_from_slice(&f32_samples);

        let mut out = Vec::new();
        while self.sample_buffer.len() >= CHUNK_SIZE {
            let sub: Vec<f32> = self.sample_buffer.drain(..CHUNK_SIZE).collect();
            let prob = match self.model.predict(&sub) {
                Ok(p) => p,
                Err(e) => {
                    tracing::error!(error = %e, "Silero inference error");
                    return out;
                }
            };
            let frame_chunk = frame_chunk_from_f32(&sub, chunk.timestamp_ms);
            let update = self.sm.process(prob, &frame_chunk);
            if self.diagnostics_enabled {
                self.last_observation = Some(VadFrameObservation {
                    frame_timestamp_ms: frame_chunk.timestamp_ms,
                    probability: prob,
                    rms: root_mean_square(&sub),
                    threshold: self.sm.threshold,
                    state: match self.sm.state {
                        InternalState::Silence => VadFrameState::Silence,
                        InternalState::Speech => VadFrameState::Speech,
                    },
                    decision: update.decision,
                    speech_run_ms: self.sm.speech_counter_ms,
                    silence_run_ms: self.sm.silence_counter_ms,
                    decision_duration_ms: update.decision_duration_ms,
                    speech_candidate_peak_probability: update.speech_candidate_peak_probability,
                });
            }
            match update.result {
                VadResult::Silence => {}
                other => out.push(other),
            }
        }
        out
    }

    fn reset(&mut self) {
        self.model.reset();
        self.sm.reset();
        self.sample_buffer.clear();
        self.last_observation = None;
        tracing::debug!("Silero VAD reset");
    }

    fn set_diagnostics_enabled(&mut self, enabled: bool) {
        self.diagnostics_enabled = enabled;
        if !enabled {
            self.last_observation = None;
        }
    }

    fn take_diagnostic_observation(&mut self) -> Option<VadFrameObservation> {
        self.last_observation.take()
    }

    fn take_pre_buffer(&mut self) -> Vec<AudioChunk> {
        self.sm.take_pre_buffer()
    }
}

fn root_mean_square(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let mean_square =
        samples.iter().map(|sample| sample * sample).sum::<f32>() / samples.len() as f32;
    mean_square.sqrt()
}

fn frame_chunk_from_f32(samples: &[f32], timestamp_ms: u64) -> AudioChunk {
    let samples: Vec<i16> = samples
        .iter()
        .map(|&f| (f.clamp(-1.0, 1.0) * 32767.0) as i16)
        .collect();
    AudioChunk {
        samples,
        sample_rate: TARGET_SAMPLE_RATE,
        channels: TARGET_CHANNELS,
        timestamp_ms,
    }
}

fn chunk_duration_ms(chunk: &AudioChunk) -> u32 {
    if chunk.sample_rate == 0 || chunk.channels == 0 {
        return 0;
    }
    ((chunk.samples.len() as u64 * 1000) / (chunk.sample_rate as u64 * chunk.channels as u64))
        as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_chunk(samples: &[i16], timestamp_ms: u64) -> AudioChunk {
        AudioChunk {
            samples: samples.to_vec(),
            sample_rate: TARGET_SAMPLE_RATE,
            channels: TARGET_CHANNELS,
            timestamp_ms,
        }
    }

    fn silence_chunk(timestamp_ms: u64, num_samples: usize) -> AudioChunk {
        make_chunk(&vec![0i16; num_samples], timestamp_ms)
    }

    fn sine_chunk(freq_hz: f32, timestamp_ms: u64, num_samples: usize) -> AudioChunk {
        let samples: Vec<i16> = (0..num_samples)
            .map(|i| {
                let t = i as f32 / TARGET_SAMPLE_RATE as f32;
                ((2.0 * std::f32::consts::PI * freq_hz * t).sin() * 16000.0) as i16
            })
            .collect();
        make_chunk(&samples, timestamp_ms)
    }

    #[test]
    fn sm_silence_stays_silence() {
        let mut sm = VadStateMachine::new(0.5, 300, 100, 500);
        for i in 0..10 {
            let chunk = silence_chunk(i * 30, CHUNK_SIZE);
            assert_eq!(sm.process(0.1, &chunk).result, VadResult::Silence);
        }
    }

    #[test]
    fn sm_silence_to_speech_and_back() {
        let mut sm = VadStateMachine::new(0.5, 300, 100, 500);
        let chunk_ms = (CHUNK_SIZE as u64 * 1000 / TARGET_SAMPLE_RATE as u64) as u32;

        let min_chunks = 100u32.div_ceil(chunk_ms);
        let mut got_start = false;
        for i in 0..min_chunks + 2 {
            let c = make_chunk(&vec![16000i16; CHUNK_SIZE], i as u64 * chunk_ms as u64);
            let r = sm.process(0.8, &c).result;
            if r == VadResult::SpeechStart {
                got_start = true;
            }
            if got_start && r == VadResult::Speech {
                break;
            }
        }
        assert!(got_start, "should transition to SpeechStart");

        let silence_chunks = 500u32.div_ceil(chunk_ms);
        let mut got_end = false;
        for i in 0..silence_chunks + 2 {
            let c = silence_chunk(i as u64 * chunk_ms as u64, CHUNK_SIZE);
            let r = sm.process(0.1, &c).result;
            if r == VadResult::SpeechEnd {
                got_end = true;
                break;
            }
        }
        assert!(got_end, "should transition to SpeechEnd");
    }

    #[test]
    fn sm_short_clicks_ignored() {
        let mut sm = VadStateMachine::new(0.5, 300, 200, 500);

        let chunk = make_chunk(&vec![16000i16; CHUNK_SIZE], 0);
        let result = sm.process(0.8, &chunk).result;
        assert_eq!(
            result,
            VadResult::Silence,
            "single short chunk should not trigger speech"
        );

        let silence = silence_chunk(32, CHUNK_SIZE);
        let result = sm.process(0.1, &silence).result;
        assert_eq!(result, VadResult::Silence);

        assert_eq!(
            sm.speech_counter_ms, 0,
            "speech counter should reset on non-speech"
        );
    }

    #[test]
    fn sm_pre_buffer_collected_on_speech_start() {
        let mut sm = VadStateMachine::new(0.5, 300, 100, 500);

        for i in 0..5 {
            let chunk = silence_chunk(i * 32, CHUNK_SIZE);
            sm.update_pre_buffer(&chunk);
            sm.process(0.1, &chunk);
        }
        assert!(
            !sm.pre_buffer.is_empty(),
            "pre-buffer should accumulate silence"
        );

        let chunk_ms = (CHUNK_SIZE as u64 * 1000 / TARGET_SAMPLE_RATE as u64) as u32;
        let min_chunks = 100u32.div_ceil(chunk_ms);
        for i in 0..min_chunks {
            let c = make_chunk(&vec![16000i16; CHUNK_SIZE], (5 + i) as u64 * 32);
            sm.process(0.8, &c);
        }

        let pre = sm.take_pre_buffer();
        assert!(
            !pre.is_empty(),
            "pre-buffer should be collected on SpeechStart"
        );
    }

    #[test]
    fn sm_reset_clears_state() {
        let mut sm = VadStateMachine::new(0.5, 300, 100, 500);
        let chunk = make_chunk(&vec![16000i16; CHUNK_SIZE], 0);
        sm.process(0.9, &chunk);
        sm.update_pre_buffer(&chunk);
        sm.reset();
        assert_eq!(sm.state, InternalState::Silence);
        assert!(sm.pre_buffer.is_empty());
        assert!(sm.pre_buffer_collected.is_empty());
        assert_eq!(sm.speech_counter_ms, 0);
        assert_eq!(sm.silence_counter_ms, 0);
    }

    #[test]
    fn sm_pre_buffer_respects_duration_limit() {
        let mut sm = VadStateMachine::new(0.5, 100, 100, 500);

        for i in 0..10 {
            let chunk = silence_chunk(i * 32, CHUNK_SIZE);
            sm.update_pre_buffer(&chunk);
        }

        let total_ms: u32 = sm.pre_buffer.iter().map(chunk_duration_ms).sum();
        assert!(
            total_ms <= 200,
            "pre-buffer should be limited, got {total_ms}ms"
        );
    }

    #[test]
    fn sm_speech_continues_until_min_silence() {
        let mut sm = VadStateMachine::new(0.5, 300, 100, 500);

        let chunk_ms = (CHUNK_SIZE as u64 * 1000 / TARGET_SAMPLE_RATE as u64) as u32;
        let min_chunks = 100u32.div_ceil(chunk_ms);

        for i in 0..min_chunks {
            let c = make_chunk(&vec![16000i16; CHUNK_SIZE], i as u64 * 32);
            sm.process(0.8, &c);
        }
        assert_eq!(sm.state, InternalState::Speech);

        let one_silence = silence_chunk(100, CHUNK_SIZE);
        let result = sm.process(0.1, &one_silence).result;
        assert_eq!(
            result,
            VadResult::Speech,
            "brief silence should not end speech"
        );
    }

    #[test]
    fn i16_to_f32_conversion() {
        let samples = vec![0i16, 16384, -16384, 32767, -32768];
        let f32_samples = SileroVad::i16_to_f32(&samples);
        assert!((f32_samples[0]).abs() < f32::EPSILON);
        assert!((f32_samples[1] - 0.5).abs() < 0.01);
        assert!((f32_samples[2] + 0.5).abs() < 0.01);
        assert!(f32_samples[3] <= 1.0);
        assert!(f32_samples[4] >= -1.0);
    }

    #[test]
    fn sm_reports_rejected_speech_candidate() {
        let mut sm = VadStateMachine::new(0.5, 300, 100, 500);
        let speech = make_chunk(&vec![8000i16; CHUNK_SIZE], 0);
        let silence = silence_chunk(32, CHUNK_SIZE);

        let started = sm.process(0.72, &speech);
        assert_eq!(started.decision, VadDecision::SpeechCandidateStarted);
        assert_eq!(started.decision_duration_ms, Some(32));

        let rejected = sm.process(0.2, &silence);
        assert_eq!(rejected.decision, VadDecision::SpeechCandidateRejected);
        assert_eq!(rejected.decision_duration_ms, Some(32));
        assert_eq!(rejected.speech_candidate_peak_probability, Some(0.72));
    }

    #[test]
    fn sm_reports_recovered_silence_candidate() {
        let mut sm = VadStateMachine::new(0.5, 300, 32, 500);
        let speech = make_chunk(&vec![8000i16; CHUNK_SIZE], 0);
        assert_eq!(sm.process(0.8, &speech).result, VadResult::SpeechStart);

        let silence = silence_chunk(32, CHUNK_SIZE);
        let started = sm.process(0.1, &silence);
        assert_eq!(started.decision, VadDecision::SilenceCandidateStarted);

        let recovered = sm.process(0.8, &speech);
        assert_eq!(recovered.decision, VadDecision::SilenceCandidateRejected);
        assert_eq!(recovered.decision_duration_ms, Some(32));
    }

    #[test]
    fn rms_uses_normalized_samples() {
        assert_eq!(root_mean_square(&[]), 0.0);
        assert!((root_mean_square(&[0.5, -0.5]) - 0.5).abs() < f32::EPSILON);
    }

    #[test]
    fn chunk_duration_calculation() {
        let chunk = AudioChunk {
            samples: vec![0i16; 512],
            sample_rate: 16000,
            channels: 1,
            timestamp_ms: 0,
        };
        let ms = chunk_duration_ms(&chunk);
        assert_eq!(ms, 32, "512 samples at 16kHz = 32ms");
    }

    #[test]
    fn chunk_duration_stereo() {
        let chunk = AudioChunk {
            samples: vec![0i16; 1024],
            sample_rate: 16000,
            channels: 2,
            timestamp_ms: 0,
        };
        let ms = chunk_duration_ms(&chunk);
        assert_eq!(ms, 32, "1024 samples / 2 channels at 16kHz = 32ms");
    }

    #[test]
    #[ignore = "requires Silero ONNX model file"]
    fn silero_vad_silence_only() {
        let config = VadConfig::default();
        let mut vad = SileroVad::new(&config).expect("model load");
        for i in 0..20 {
            let chunk = silence_chunk(i * 32, CHUNK_SIZE);
            assert!(vad.process_chunk(&chunk).is_empty());
        }
    }

    #[test]
    #[ignore = "requires Silero ONNX model file"]
    fn silero_vad_speech_detected() {
        let config = VadConfig::default();
        let mut vad = SileroVad::new(&config).expect("model load");

        let mut states = vec![];
        for i in 0..30 {
            let chunk = sine_chunk(300.0, i * 32, CHUNK_SIZE);
            states.extend(vad.process_chunk(&chunk));
        }
        for i in 30..60 {
            let chunk = silence_chunk(i * 32, CHUNK_SIZE);
            states.extend(vad.process_chunk(&chunk));
        }

        assert!(
            states.contains(&VadResult::SpeechStart),
            "should detect speech start"
        );
        assert!(
            states.contains(&VadResult::SpeechEnd),
            "should detect speech end"
        );
    }
}
