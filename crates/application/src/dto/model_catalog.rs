//! Registry of known-good downloadable models (pure data, no I/O).
//! The wizard offers these per language; the infrastructure downloader
//! fetches and installs them under `./models`.

use serde::{Deserialize, Serialize};

use super::language::Language;
use super::SttEngineKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArchiveKind {
    /// Zip archive containing a single top-level model directory.
    Zip,
    /// A single file downloaded as-is.
    None,
}

#[derive(Debug, Clone, Copy)]
pub struct ModelDownloadSpec {
    pub id: &'static str,
    pub engine: Option<SttEngineKind>,
    pub language: Option<Language>,
    pub url: &'static str,
    pub archive: ArchiveKind,
    /// Final name under the models dir (directory for archives, file otherwise).
    pub target_name: &'static str,
    pub approx_bytes: u64,
    pub sha256: Option<&'static str>,
}

const VOSK_SMALL_RU: ModelDownloadSpec = ModelDownloadSpec {
    id: "vosk-small-ru-0.22",
    engine: Some(SttEngineKind::Vosk),
    language: Some(Language::Ru),
    url: "https://alphacephei.com/vosk/models/vosk-model-small-ru-0.22.zip",
    archive: ArchiveKind::Zip,
    target_name: "vosk-model-small-ru-0.22",
    approx_bytes: 46_000_000,
    sha256: None,
};

const VOSK_SMALL_EN_US: ModelDownloadSpec = ModelDownloadSpec {
    id: "vosk-small-en-us-0.15",
    engine: Some(SttEngineKind::Vosk),
    language: Some(Language::En),
    url: "https://alphacephei.com/vosk/models/vosk-model-small-en-us-0.15.zip",
    archive: ArchiveKind::Zip,
    target_name: "vosk-model-small-en-us-0.15",
    approx_bytes: 41_000_000,
    sha256: None,
};

const SILERO_VAD: ModelDownloadSpec = ModelDownloadSpec {
    id: "silero-vad",
    engine: None,
    language: None,
    url: "https://raw.githubusercontent.com/snakers4/silero-vad/master/src/silero_vad/data/silero_vad.onnx",
    archive: ArchiveKind::None,
    target_name: "silero_vad.onnx",
    approx_bytes: 2_400_000,
    sha256: None,
};

const BUILTIN_SPECS: &[ModelDownloadSpec] = &[VOSK_SMALL_RU, VOSK_SMALL_EN_US, SILERO_VAD];

pub fn builtin_model_specs() -> &'static [ModelDownloadSpec] {
    BUILTIN_SPECS
}

pub fn spec_by_id(id: &str) -> Option<&'static ModelDownloadSpec> {
    BUILTIN_SPECS.iter().find(|s| s.id == id)
}

/// The STT model the wizard suggests for a given app language.
pub fn suggested_stt_spec(lang: Language) -> &'static ModelDownloadSpec {
    match lang {
        Language::Ru => &VOSK_SMALL_RU,
        Language::En => &VOSK_SMALL_EN_US,
    }
}

pub fn vad_spec() -> &'static ModelDownloadSpec {
    &SILERO_VAD
}

/// Default install path (relative, next to the executable) for a spec.
pub fn default_install_path(spec: &ModelDownloadSpec) -> String {
    format!("./models/{}", spec.target_name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_has_a_suggested_stt_model() {
        for lang in Language::ALL {
            let spec = suggested_stt_spec(lang);
            assert_eq!(spec.language, Some(lang));
            assert!(spec.url.starts_with("https://"));
        }
    }

    #[test]
    fn spec_ids_are_unique_and_resolvable() {
        for spec in builtin_model_specs() {
            assert_eq!(spec_by_id(spec.id).map(|s| s.id), Some(spec.id));
        }
        let mut ids: Vec<_> = builtin_model_specs().iter().map(|s| s.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), builtin_model_specs().len());
    }
}
