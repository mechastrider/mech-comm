//! Registry of known-good downloadable models (pure data, no I/O).
//! The wizard offers these per language; the infrastructure downloader
//! fetches and installs them under `./models`.

use serde::{Deserialize, Serialize};

use super::app_config::SherpaMode;
use super::language::Language;
use super::SttEngineKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArchiveKind {
    /// Zip archive containing a single top-level model directory.
    Zip,
    /// Tar.bz2 archive containing a single top-level model directory.
    TarBz2,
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

const SHERPA_STREAMING_EN: ModelDownloadSpec = ModelDownloadSpec {
    id: "sherpa-onnx-streaming-zipformer-en-2023-06-26",
    engine: Some(SttEngineKind::Sherpa),
    language: Some(Language::En),
    url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-streaming-zipformer-en-2023-06-26.tar.bz2",
    archive: ArchiveKind::TarBz2,
    target_name: "sherpa-onnx-streaming-zipformer-en-2023-06-26",
    approx_bytes: 310_414_022,
    sha256: Some("639e25b578e9e997131402199419c13a941f8e4e198e2da1ce57dbf5cf401282"),
};

const SHERPA_OFFLINE_RU: ModelDownloadSpec = ModelDownloadSpec {
    id: "sherpa-onnx-small-zipformer-ru-2024-09-18",
    engine: Some(SttEngineKind::Sherpa),
    language: Some(Language::Ru),
    url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-small-zipformer-ru-2024-09-18.tar.bz2",
    archive: ArchiveKind::TarBz2,
    target_name: "sherpa-onnx-small-zipformer-ru-2024-09-18",
    approx_bytes: 109_906_654,
    sha256: Some("f766cea7df7e7204a5eac9edfba2d05e7546523a88e803f4a110b1865358d51a"),
};

const SILERO_VAD: ModelDownloadSpec = ModelDownloadSpec {
    id: "silero-vad",
    engine: None,
    language: None,
    url: "https://raw.githubusercontent.com/snakers4/silero-vad/b163605b3f44c3aadf28f97b125a2f7c461e9a7f/src/silero_vad/data/silero_vad.onnx",
    archive: ArchiveKind::None,
    target_name: "silero_vad.onnx",
    approx_bytes: 2_327_524,
    sha256: Some("1a153a22f4509e292a94e67d6f9b85e8deb25b4988682b7e174c65279d8788e3"),
};

const BUILTIN_SPECS: &[ModelDownloadSpec] = &[SHERPA_STREAMING_EN, SHERPA_OFFLINE_RU, SILERO_VAD];

pub fn builtin_model_specs() -> &'static [ModelDownloadSpec] {
    BUILTIN_SPECS
}

pub fn spec_by_id(id: &str) -> Option<&'static ModelDownloadSpec> {
    BUILTIN_SPECS.iter().find(|s| s.id == id)
}

/// The STT model the wizard suggests for a given app language.
pub fn suggested_stt_spec(lang: Language) -> &'static ModelDownloadSpec {
    match lang {
        Language::Ru => &SHERPA_OFFLINE_RU,
        Language::En => &SHERPA_STREAMING_EN,
    }
}

/// Default Sherpa mode and install folder name for a given app language.
pub fn suggested_sherpa_setup(lang: Language) -> (SherpaMode, &'static str) {
    match lang {
        Language::En => (
            SherpaMode::StreamingTransducer,
            "sherpa-onnx-streaming-zipformer-en-2023-06-26",
        ),
        Language::Ru => (
            SherpaMode::OfflineTransducer,
            "sherpa-onnx-small-zipformer-ru-2024-09-18",
        ),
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
            assert_eq!(spec.engine, Some(SttEngineKind::Sherpa));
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

    #[test]
    fn builtin_catalog_has_sherpa_models_and_vad_only() {
        let specs = builtin_model_specs();
        assert_eq!(specs.len(), 3);
        assert!(specs.iter().any(|s| s.id == SHERPA_STREAMING_EN.id));
        assert!(specs.iter().any(|s| s.id == SHERPA_OFFLINE_RU.id));
        assert!(specs.iter().any(|s| s.id == SILERO_VAD.id));
        assert!(!specs.iter().any(|s| s.id.contains("vosk")));
    }

    #[test]
    fn every_builtin_download_has_a_valid_sha256() {
        for spec in builtin_model_specs() {
            let sha256 = spec.sha256.expect("builtin downloads must be pinned");
            assert_eq!(sha256.len(), 64, "invalid sha256 length for {}", spec.id);
            assert!(
                sha256.bytes().all(|byte| byte.is_ascii_hexdigit()),
                "invalid sha256 characters for {}",
                spec.id
            );
        }
    }

    #[test]
    fn suggested_sherpa_setup_maps_language_to_mode_and_dir() {
        let (en_mode, en_dir) = suggested_sherpa_setup(Language::En);
        assert_eq!(en_mode, SherpaMode::StreamingTransducer);
        assert_eq!(en_dir, SHERPA_STREAMING_EN.target_name);

        let (ru_mode, ru_dir) = suggested_sherpa_setup(Language::Ru);
        assert_eq!(ru_mode, SherpaMode::OfflineTransducer);
        assert_eq!(ru_dir, SHERPA_OFFLINE_RU.target_name);
    }
}
