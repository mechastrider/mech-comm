use serde::{Deserialize, Serialize};

use super::settings_state::UiPreferences;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AppConfig {
    #[serde(default)]
    pub audio: AudioConfig,
    #[serde(default)]
    pub vad: VadConfig,
    #[serde(default)]
    pub stt: SttConfig,
    #[serde(default)]
    pub keyboard: KeyboardConfig,
    #[serde(default)]
    pub active_preset_id: Option<String>,
    #[serde(default)]
    pub ui: UiPreferences,
    #[serde(default)]
    pub command_analyzer: CommandAnalyzerConfig,
    #[serde(default)]
    pub dev: DevConfig,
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
}

fn default_language() -> String {
    "ru".into()
}

impl Default for SttConfig {
    fn default() -> Self {
        Self {
            engine: SttEngineKind::Vosk,
            model_path: String::new(),
            language: default_language(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SttEngineKind {
    #[default]
    Vosk,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum CommandAnalyzerVersion {
    #[default]
    V1,
    V2,
}

const DEFAULT_PHONEME_THRESHOLDS: &[f32] = &[0.90, 0.85, 0.80];
const DEFAULT_LEVENSHTEIN_THRESHOLDS: &[f32] = &[0.85, 0.75, 0.70];
const DEFAULT_MAX_NGRAM_LENGTH: usize = 4;

fn default_phoneme_thresholds() -> Vec<f32> {
    DEFAULT_PHONEME_THRESHOLDS.to_vec()
}

fn default_levenshtein_thresholds() -> Vec<f32> {
    DEFAULT_LEVENSHTEIN_THRESHOLDS.to_vec()
}

fn default_max_ngram_length() -> usize {
    DEFAULT_MAX_NGRAM_LENGTH
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CommandAnalyzerConfig {
    #[serde(default)]
    pub version: CommandAnalyzerVersion,
    #[serde(default = "default_phoneme_thresholds")]
    pub phoneme_thresholds: Vec<f32>,
    #[serde(default = "default_levenshtein_thresholds")]
    pub levenshtein_thresholds: Vec<f32>,
    #[serde(default = "default_max_ngram_length")]
    pub max_ngram_length: usize,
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
            version: CommandAnalyzerVersion::default(),
            phoneme_thresholds: default_phoneme_thresholds(),
            levenshtein_thresholds: default_levenshtein_thresholds(),
            max_ngram_length: default_max_ngram_length(),
        }
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            audio: AudioConfig::default(),
            vad: VadConfig::default(),
            stt: SttConfig {
                engine: SttEngineKind::Vosk,
                model_path: String::new(),
                language: "ru".into(),
            },
            keyboard: KeyboardConfig::default(),
            active_preset_id: None,
            ui: UiPreferences::default(),
            command_analyzer: CommandAnalyzerConfig::default(),
            dev: DevConfig::default(),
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
            },
            keyboard: KeyboardConfig {
                mode: KeyInputMode::ScanCode,
                default_delay_ms: 50,
                profile: Some("gaming".into()),
            },
            active_preset_id: Some("preset_1".into()),
            ui: UiPreferences::default(),
            command_analyzer: CommandAnalyzerConfig {
                version: CommandAnalyzerVersion::V2,
                phoneme_thresholds: vec![0.90, 0.85, 0.80],
                levenshtein_thresholds: vec![0.85, 0.75, 0.70],
                max_ngram_length: 4,
            },
            dev: DevConfig::default(),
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
        assert!(config.active_preset_id.is_none());
        assert_eq!(config.command_analyzer.version, CommandAnalyzerVersion::V1);
        assert_eq!(config.command_analyzer.max_ngram_length, 4);
        assert!(!config.dev.enabled);
        assert!(!config.dev.diagnostics.write_audio_segments);
    }
}
