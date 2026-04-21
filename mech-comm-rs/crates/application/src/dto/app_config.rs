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
    }
}
