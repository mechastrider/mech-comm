use serde::{Deserialize, Serialize};

use super::language::Language;
use super::settings_state::UiPreferences;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AppConfig {
    #[serde(default)]
    pub language: Language,
    #[serde(default)]
    pub audio: AudioConfig,
    #[serde(default)]
    pub vad: VadConfig,
    #[serde(default)]
    pub stt: SttConfig,
    #[serde(default)]
    pub keyboard: KeyboardConfig,
    #[serde(default)]
    pub active_profile_id: Option<String>,
    #[serde(default)]
    pub ui: UiPreferences,
    #[serde(default)]
    pub command_analyzer: CommandAnalyzerConfig,
    #[serde(default)]
    pub dev: DevConfig,
    #[serde(default)]
    pub obs_overlay: ObsOverlayConfig,
}

/// OBS Custom Browser Dock (operator-only panel).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ObsOverlayConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_obs_listen_port")]
    pub listen_port: u16,
    #[serde(default)]
    pub layout: ObsOverlayLayout,
    #[serde(default)]
    pub density: ObsOverlayDensity,
    #[serde(default)]
    pub log_mode: ObsOverlayLogMode,
    #[serde(default = "default_obs_max_events")]
    pub max_events: usize,
    #[serde(default = "default_obs_font_size_px")]
    pub font_size_px: u16,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ObsOverlayLayout {
    #[default]
    Auto,
    Vertical,
    Horizontal,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ObsOverlayDensity {
    #[default]
    Normal,
    Compact,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ObsOverlayLogMode {
    Stream,
    Debug,
    #[default]
    MirrorApp,
}

fn default_obs_listen_port() -> u16 {
    17878
}

fn default_obs_max_events() -> usize {
    50
}

fn default_obs_font_size_px() -> u16 {
    12
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AudioConfig {
    pub device_id: Option<String>,
    pub sample_rate: u32,
    pub channels: u16,
    pub frame_ms: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VadConfig {
    pub model_path: Option<String>,
    pub threshold: f32,
    pub pre_buffer_ms: u32,
    pub min_speech_ms: u32,
    pub min_silence_ms: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SttConfig {
    #[serde(default)]
    pub engine: SttEngineKind,
    #[serde(default)]
    pub model_path: String,
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default)]
    pub sherpa: SherpaConfig,
}

fn default_language() -> String {
    "ru".into()
}

impl Default for SttConfig {
    fn default() -> Self {
        Self {
            engine: SttEngineKind::Sherpa,
            model_path: String::new(),
            language: default_language(),
            sherpa: SherpaConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SttEngineKind {
    Vosk,
    #[default]
    Sherpa,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SherpaConfig {
    #[serde(default)]
    pub mode: SherpaMode,
    #[serde(default)]
    pub model_dir: String,
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default = "default_sherpa_num_threads")]
    pub num_threads: i32,
    #[serde(default = "default_sherpa_decoding_method")]
    pub decoding_method: String,
    #[serde(default = "default_sherpa_hotwords_score")]
    pub hotwords_score: f32,
    #[serde(default)]
    pub hotwords_mode: SherpaHotwordsMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SherpaMode {
    #[default]
    StreamingTransducer,
    OfflineTransducer,
    OfflineSenseVoice,
    /// NeMo EncDec CTC (e.g. GigaAM-v3 CTC exports for sherpa-onnx).
    OfflineNemoCtc,
    /// NeMo transducer / RNN-T (e.g. GigaAM-v3 RNNT; requires model_type=nemo_transducer).
    OfflineNemoTransducer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SherpaHotwordsMode {
    #[default]
    Words,
    Phrases,
}

fn default_sherpa_num_threads() -> i32 {
    2
}

fn default_sherpa_decoding_method() -> String {
    "greedy_search".into()
}

fn default_sherpa_hotwords_score() -> f32 {
    2.5
}

impl Default for SherpaConfig {
    fn default() -> Self {
        Self {
            mode: SherpaMode::StreamingTransducer,
            model_dir: String::new(),
            language: default_language(),
            num_threads: default_sherpa_num_threads(),
            decoding_method: default_sherpa_decoding_method(),
            hotwords_score: default_sherpa_hotwords_score(),
            hotwords_mode: SherpaHotwordsMode::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct KeyboardConfig {
    pub mode: KeyInputMode,
    pub default_delay_ms: u64,
    pub profile: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum KeyInputMode {
    VK,
    #[default]
    ScanCode,
    ScanCodeWithExtended,
}

const DEFAULT_PHONEME_THRESHOLDS: &[f32] = &[0.90, 0.85, 0.80];
const DEFAULT_LEVENSHTEIN_THRESHOLDS: &[f32] = &[0.85, 0.75, 0.70];
const DEFAULT_MAX_NGRAM_LENGTH: usize = 8;
const DEFAULT_MIN_CONFIDENCE: f32 = 0.70;
const DEFAULT_V3_EARLY_GATE_MAX_WORDS: usize = 8;
const DEFAULT_V3_TOP_N: usize = 5;
const DEFAULT_V3_SHORT_WORD_MAX_LEN: usize = 3;
const DEFAULT_LONG_UTTERANCE_MIN_WORDS: usize = 8;
const DEFAULT_MIN_COVERAGE_RATIO: f32 = 0.65;
const DEFAULT_MAX_EXTRA_WORDS: usize = 3;

fn default_phoneme_thresholds() -> Vec<f32> {
    DEFAULT_PHONEME_THRESHOLDS.to_vec()
}

fn default_levenshtein_thresholds() -> Vec<f32> {
    DEFAULT_LEVENSHTEIN_THRESHOLDS.to_vec()
}

fn default_max_ngram_length() -> usize {
    DEFAULT_MAX_NGRAM_LENGTH
}

fn default_min_confidence() -> f32 {
    DEFAULT_MIN_CONFIDENCE
}

fn default_v3_early_gate_max_words() -> usize {
    DEFAULT_V3_EARLY_GATE_MAX_WORDS
}

fn default_v3_top_n() -> usize {
    DEFAULT_V3_TOP_N
}

fn default_v3_short_word_max_len() -> usize {
    DEFAULT_V3_SHORT_WORD_MAX_LEN
}

fn default_long_utterance_min_words() -> usize {
    DEFAULT_LONG_UTTERANCE_MIN_WORDS
}

fn default_min_coverage_ratio() -> f32 {
    DEFAULT_MIN_COVERAGE_RATIO
}

fn default_max_extra_words() -> usize {
    DEFAULT_MAX_EXTRA_WORDS
}

fn default_execution_gate_enabled() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CommandAnalyzerConfig {
    #[serde(default = "default_phoneme_thresholds")]
    pub phoneme_thresholds: Vec<f32>,
    #[serde(default = "default_levenshtein_thresholds")]
    pub levenshtein_thresholds: Vec<f32>,
    #[serde(default = "default_max_ngram_length")]
    pub max_ngram_length: usize,
    #[serde(default = "default_min_confidence")]
    pub min_confidence: f32,
    #[serde(default)]
    pub v3: CommandAnalyzerV3Config,
    #[serde(default)]
    pub execution_gate: CommandExecutionGateConfig,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct CommandAnalyzerV3Config {
    #[serde(default = "default_v3_early_gate_max_words")]
    pub early_gate_max_words: usize,
    #[serde(default = "default_v3_top_n")]
    pub top_n: usize,
    #[serde(default = "default_v3_short_word_max_len")]
    pub short_word_max_len: usize,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct CommandExecutionGateConfig {
    #[serde(default = "default_execution_gate_enabled")]
    pub enabled: bool,
    #[serde(default = "default_long_utterance_min_words")]
    pub long_utterance_min_words: usize,
    #[serde(default = "default_min_coverage_ratio")]
    pub min_coverage_ratio: f32,
    #[serde(default = "default_max_extra_words")]
    pub max_extra_words: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct DevConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub diagnostics: DevDiagnosticsConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DevDiagnosticsConfig {
    pub dir: String,
    pub max_sessions: usize,
    pub log_jsonl: bool,
    pub write_audio_segments: bool,
    pub include_prebuffer_in_audio: bool,
}

impl Default for CommandAnalyzerConfig {
    fn default() -> Self {
        Self {
            phoneme_thresholds: default_phoneme_thresholds(),
            levenshtein_thresholds: default_levenshtein_thresholds(),
            max_ngram_length: default_max_ngram_length(),
            min_confidence: default_min_confidence(),
            v3: CommandAnalyzerV3Config::default(),
            execution_gate: CommandExecutionGateConfig::default(),
        }
    }
}

impl Default for CommandAnalyzerV3Config {
    fn default() -> Self {
        Self {
            early_gate_max_words: default_v3_early_gate_max_words(),
            top_n: default_v3_top_n(),
            short_word_max_len: default_v3_short_word_max_len(),
        }
    }
}

impl Default for CommandExecutionGateConfig {
    fn default() -> Self {
        Self {
            enabled: default_execution_gate_enabled(),
            long_utterance_min_words: default_long_utterance_min_words(),
            min_coverage_ratio: default_min_coverage_ratio(),
            max_extra_words: default_max_extra_words(),
        }
    }
}

impl AppConfig {
    /// Language for interface texts. Currently coupled to the single app
    /// language switch; kept as a separate accessor so UI and command
    /// languages can diverge later without touching call sites.
    pub fn ui_language(&self) -> Language {
        self.language
    }

    /// Language for command profiles, phonetic matching, and STT defaults.
    pub fn command_language(&self) -> Language {
        self.language
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            language: Language::default(),
            audio: AudioConfig::default(),
            vad: VadConfig::default(),
            stt: SttConfig {
                engine: SttEngineKind::Sherpa,
                model_path: String::new(),
                language: "ru".into(),
                sherpa: SherpaConfig::default(),
            },
            keyboard: KeyboardConfig::default(),
            active_profile_id: None,
            ui: UiPreferences::default(),
            command_analyzer: CommandAnalyzerConfig::default(),
            dev: DevConfig::default(),
            obs_overlay: ObsOverlayConfig::default(),
        }
    }
}

impl Default for ObsOverlayConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            listen_port: default_obs_listen_port(),
            layout: ObsOverlayLayout::Auto,
            density: ObsOverlayDensity::Normal,
            log_mode: ObsOverlayLogMode::MirrorApp,
            max_events: default_obs_max_events(),
            font_size_px: default_obs_font_size_px(),
        }
    }
}

impl Default for AudioConfig {
    fn default() -> Self {
        Self {
            device_id: None,
            sample_rate: 16000,
            channels: 1,
            frame_ms: 30,
        }
    }
}

impl Default for VadConfig {
    fn default() -> Self {
        Self {
            model_path: None,
            threshold: 0.5,
            pre_buffer_ms: 300,
            min_speech_ms: 100,
            min_silence_ms: 500,
        }
    }
}

impl Default for KeyboardConfig {
    fn default() -> Self {
        Self {
            mode: KeyInputMode::ScanCodeWithExtended,
            default_delay_ms: 50,
            profile: None,
        }
    }
}

impl Default for DevDiagnosticsConfig {
    fn default() -> Self {
        Self {
            dir: "./var/diag".into(),
            max_sessions: 20,
            log_jsonl: true,
            write_audio_segments: false,
            include_prebuffer_in_audio: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_config_roundtrip_json() {
        let config = AppConfig {
            language: Language::Ru,
            audio: AudioConfig {
                device_id: Some("dev0".into()),
                sample_rate: 16000,
                channels: 1,
                frame_ms: 30,
            },
            vad: VadConfig {
                model_path: Some("models/silero_vad.onnx".into()),
                threshold: 0.6,
                pre_buffer_ms: 200,
                min_speech_ms: 150,
                min_silence_ms: 400,
            },
            stt: SttConfig {
                engine: SttEngineKind::Vosk,
                model_path: "models/vosk-ru".into(),
                language: "ru".into(),
                sherpa: SherpaConfig::default(),
            },
            keyboard: KeyboardConfig {
                mode: KeyInputMode::ScanCode,
                default_delay_ms: 50,
                profile: Some("gaming".into()),
            },
            active_profile_id: Some("profile_1".into()),
            ui: UiPreferences::default(),
            command_analyzer: CommandAnalyzerConfig {
                phoneme_thresholds: vec![0.90, 0.85, 0.80],
                levenshtein_thresholds: vec![0.85, 0.75, 0.70],
                max_ngram_length: 8,
                min_confidence: 0.70,
                v3: CommandAnalyzerV3Config::default(),
                execution_gate: CommandExecutionGateConfig::default(),
            },
            dev: DevConfig::default(),
            obs_overlay: ObsOverlayConfig::default(),
        };

        let json = serde_json::to_string(&config).unwrap();
        let deserialized: AppConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(config, deserialized);
    }

    #[test]
    fn app_config_default_values() {
        let config = AppConfig::default();
        assert_eq!(config.audio.sample_rate, 16000);
        assert_eq!(config.keyboard.mode, KeyInputMode::ScanCodeWithExtended);
        assert!(config.active_profile_id.is_none());
        assert_eq!(config.command_analyzer.max_ngram_length, 8);
        assert_eq!(config.command_analyzer.min_confidence, 0.70);
        assert_eq!(config.command_analyzer.v3.early_gate_max_words, 8);
        assert_eq!(config.command_analyzer.v3.top_n, 5);
        assert_eq!(config.command_analyzer.v3.short_word_max_len, 3);
        assert!(config.command_analyzer.execution_gate.enabled);
        assert_eq!(
            config
                .command_analyzer
                .execution_gate
                .long_utterance_min_words,
            8
        );
        assert_eq!(config.command_analyzer.execution_gate.max_extra_words, 3);
        assert!(!config.dev.enabled);
        assert!(!config.dev.diagnostics.write_audio_segments);
        assert_eq!(config.stt.sherpa.mode, SherpaMode::StreamingTransducer);
        assert_eq!(config.stt.sherpa.num_threads, 2);
        assert_eq!(config.stt.sherpa.decoding_method, "greedy_search");
        assert_eq!(config.stt.sherpa.hotwords_score, 2.5);
        assert_eq!(config.stt.sherpa.hotwords_mode, SherpaHotwordsMode::Words);
        assert_eq!(config.stt.engine, SttEngineKind::Sherpa);
    }

    #[test]
    fn sherpa_config_roundtrip_json() {
        let config = SttConfig {
            engine: SttEngineKind::Sherpa,
            sherpa: SherpaConfig {
                mode: SherpaMode::OfflineTransducer,
                model_dir: "models/sherpa-sense-voice".into(),
                language: "ru".into(),
                num_threads: 4,
                decoding_method: "modified_beam_search".into(),
                hotwords_score: 2.2,
                hotwords_mode: SherpaHotwordsMode::Words,
            },
            ..SttConfig::default()
        };

        let json = serde_json::to_string(&config).unwrap();
        let deserialized: SttConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(config, deserialized);
    }
}
