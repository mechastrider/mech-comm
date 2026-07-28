//! Registry of known-good downloadable models (pure data, no I/O).
//! The wizard offers these per language; the infrastructure downloader
//! fetches and installs them under `./models`.

use serde::{Deserialize, Serialize};

use super::app_config::{SherpaConfig, SherpaMode};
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
    /// Sherpa runtime mode required by this STT package (None for VAD / non-Sherpa).
    pub sherpa_mode: Option<SherpaMode>,
    /// Short UI label (English); wizard i18n may override.
    pub display_name: &'static str,
    /// Preferred default for the language when multiple STT options exist.
    pub recommended: bool,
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
    sherpa_mode: Some(SherpaMode::StreamingTransducer),
    display_name: "Zipformer EN (streaming)",
    recommended: true,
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
    sherpa_mode: Some(SherpaMode::OfflineTransducer),
    display_name: "Zipformer RU (lightweight)",
    recommended: false,
    url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-small-zipformer-ru-2024-09-18.tar.bz2",
    archive: ArchiveKind::TarBz2,
    target_name: "sherpa-onnx-small-zipformer-ru-2024-09-18",
    approx_bytes: 109_906_654,
    sha256: Some("f766cea7df7e7204a5eac9edfba2d05e7546523a88e803f4a110b1865358d51a"),
};

const SHERPA_GIGAAM_V3_CTC_RU: ModelDownloadSpec = ModelDownloadSpec {
    id: "sherpa-onnx-nemo-ctc-giga-am-v3-russian-2025-12-16",
    engine: Some(SttEngineKind::Sherpa),
    language: Some(Language::Ru),
    sherpa_mode: Some(SherpaMode::OfflineNemoCtc),
    display_name: "GigaAM-v3 CTC",
    recommended: false,
    url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-nemo-ctc-giga-am-v3-russian-2025-12-16.tar.bz2",
    archive: ArchiveKind::TarBz2,
    target_name: "sherpa-onnx-nemo-ctc-giga-am-v3-russian-2025-12-16",
    approx_bytes: 163_286_197,
    sha256: Some("e1291d704460cab4a01716081170c86c12f6b15338a1534f71cc5956922adb52"),
};

const SHERPA_GIGAAM_V3_RNNT_RU: ModelDownloadSpec = ModelDownloadSpec {
    id: "sherpa-onnx-nemo-transducer-giga-am-v3-russian-2025-12-16",
    engine: Some(SttEngineKind::Sherpa),
    language: Some(Language::Ru),
    sherpa_mode: Some(SherpaMode::OfflineNemoTransducer),
    display_name: "GigaAM-v3 RNNT",
    recommended: true,
    url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-nemo-transducer-giga-am-v3-russian-2025-12-16.tar.bz2",
    archive: ArchiveKind::TarBz2,
    target_name: "sherpa-onnx-nemo-transducer-giga-am-v3-russian-2025-12-16",
    approx_bytes: 167_388_020,
    sha256: Some("20a439491904b839f35eb8efaa3d99cbfaaad0c6dcba22d06ff218bb0056772d"),
};

const SILERO_VAD: ModelDownloadSpec = ModelDownloadSpec {
    id: "silero-vad",
    engine: None,
    language: None,
    sherpa_mode: None,
    display_name: "Silero VAD",
    recommended: true,
    url: "https://raw.githubusercontent.com/snakers4/silero-vad/b163605b3f44c3aadf28f97b125a2f7c461e9a7f/src/silero_vad/data/silero_vad.onnx",
    archive: ArchiveKind::None,
    target_name: "silero_vad.onnx",
    approx_bytes: 2_327_524,
    sha256: Some("1a153a22f4509e292a94e67d6f9b85e8deb25b4988682b7e174c65279d8788e3"),
};

const BUILTIN_SPECS: &[ModelDownloadSpec] = &[
    SHERPA_STREAMING_EN,
    SHERPA_OFFLINE_RU,
    SHERPA_GIGAAM_V3_CTC_RU,
    SHERPA_GIGAAM_V3_RNNT_RU,
    SILERO_VAD,
];

pub fn builtin_model_specs() -> &'static [ModelDownloadSpec] {
    BUILTIN_SPECS
}

pub fn spec_by_id(id: &str) -> Option<&'static ModelDownloadSpec> {
    BUILTIN_SPECS.iter().find(|s| s.id == id)
}

/// Downloadable Sherpa STT packages offered for a language (wizard picker).
pub fn stt_specs_for_language(lang: Language) -> Vec<&'static ModelDownloadSpec> {
    let mut specs: Vec<_> = BUILTIN_SPECS
        .iter()
        .filter(|s| s.engine == Some(SttEngineKind::Sherpa) && s.language == Some(lang))
        .collect();
    specs.sort_by_key(|s| (!s.recommended, s.display_name));
    specs
}

/// The STT model the wizard suggests for a given app language.
pub fn suggested_stt_spec(lang: Language) -> &'static ModelDownloadSpec {
    stt_specs_for_language(lang)
        .into_iter()
        .find(|s| s.recommended)
        .or_else(|| stt_specs_for_language(lang).into_iter().next())
        .unwrap_or(match lang {
            Language::Ru => &SHERPA_GIGAAM_V3_RNNT_RU,
            Language::En => &SHERPA_STREAMING_EN,
        })
}

/// Default Sherpa mode and install folder name for a given app language.
pub fn suggested_sherpa_setup(lang: Language) -> (SherpaMode, &'static str) {
    let spec = suggested_stt_spec(lang);
    (
        spec.sherpa_mode.unwrap_or(SherpaMode::StreamingTransducer),
        spec.target_name,
    )
}

/// Folder names of catalogued Sherpa STT packages (for safe language auto-switch).
pub fn known_sherpa_target_names() -> Vec<&'static str> {
    BUILTIN_SPECS
        .iter()
        .filter(|s| s.engine == Some(SttEngineKind::Sherpa))
        .map(|s| s.target_name)
        .collect()
}

pub fn vad_spec() -> &'static ModelDownloadSpec {
    &SILERO_VAD
}

/// Default install path (relative, next to the executable) for a spec.
pub fn default_install_path(spec: &ModelDownloadSpec) -> String {
    format!("./models/{}", spec.target_name)
}

/// Infer Sherpa runtime mode from a model directory path (catalog names + heuristics).
pub fn infer_sherpa_mode_from_model_dir(path: &str, preferred: SherpaMode) -> SherpaMode {
    let normalized = path
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_ascii_lowercase();

    for spec in BUILTIN_SPECS {
        if spec.engine != Some(SttEngineKind::Sherpa) {
            continue;
        }
        let Some(mode) = spec.sherpa_mode else {
            continue;
        };
        let target = spec.target_name.to_ascii_lowercase();
        if normalized == format!("./models/{target}") || normalized.ends_with(&format!("/{target}"))
        {
            return mode;
        }
    }

    if normalized.contains("nemo-ctc") || normalized.contains("ctc-giga-am") {
        return SherpaMode::OfflineNemoCtc;
    }
    if normalized.contains("nemo-transducer") || normalized.contains("transducer-giga-am") {
        return SherpaMode::OfflineNemoTransducer;
    }
    if normalized.contains("streaming") && normalized.contains("zipformer") {
        return SherpaMode::StreamingTransducer;
    }
    if normalized.contains("zipformer") {
        return SherpaMode::OfflineTransducer;
    }

    preferred
}

/// Align `sherpa.mode` with the selected model folder when the path is recognizable.
pub fn align_sherpa_mode_from_model_dir(sherpa: &mut SherpaConfig) {
    if sherpa.model_dir.trim().is_empty() {
        return;
    }
    sherpa.mode = infer_sherpa_mode_from_model_dir(&sherpa.model_dir, sherpa.mode);
}

/// CTC / SenseVoice Sherpa exports only support greedy search; other methods abort the process.
pub fn normalize_sherpa_decoding_for_mode(sherpa: &mut SherpaConfig) {
    if matches!(
        sherpa.mode,
        SherpaMode::OfflineNemoCtc | SherpaMode::OfflineSenseVoice
    ) && sherpa.decoding_method != "greedy_search"
    {
        sherpa.decoding_method = "greedy_search".into();
    }
}

/// Path/mode alignment plus decoding constraints safe for the selected Sherpa backend.
pub fn align_sherpa_config(sherpa: &mut SherpaConfig) {
    align_sherpa_mode_from_model_dir(sherpa);
    normalize_sherpa_decoding_for_mode(sherpa);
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
            assert!(spec.recommended);
            assert!(spec.sherpa_mode.is_some());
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
    fn builtin_catalog_includes_zipformer_gigaam_and_vad() {
        let specs = builtin_model_specs();
        assert_eq!(specs.len(), 5);
        assert!(specs.iter().any(|s| s.id == SHERPA_STREAMING_EN.id));
        assert!(specs.iter().any(|s| s.id == SHERPA_OFFLINE_RU.id));
        assert!(specs.iter().any(|s| s.id == SHERPA_GIGAAM_V3_CTC_RU.id));
        assert!(specs.iter().any(|s| s.id == SHERPA_GIGAAM_V3_RNNT_RU.id));
        assert!(specs.iter().any(|s| s.id == SILERO_VAD.id));
        assert!(!specs.iter().any(|s| s.id.contains("vosk")));
    }

    #[test]
    fn russian_stt_picker_offers_zipformer_and_gigaam() {
        let ru = stt_specs_for_language(Language::Ru);
        assert!(ru.len() >= 3);
        assert_eq!(ru[0].id, SHERPA_GIGAAM_V3_RNNT_RU.id);
        assert!(ru[0].recommended);
        assert!(ru.iter().any(|s| s.id == SHERPA_OFFLINE_RU.id));
        assert!(ru.iter().any(|s| s.id == SHERPA_GIGAAM_V3_CTC_RU.id));
        assert!(ru.iter().any(|s| s.id == SHERPA_GIGAAM_V3_RNNT_RU.id));
        assert_eq!(
            ru.iter()
                .find(|s| s.id == SHERPA_GIGAAM_V3_CTC_RU.id)
                .and_then(|s| s.sherpa_mode),
            Some(SherpaMode::OfflineNemoCtc)
        );
        assert_eq!(
            ru.iter()
                .find(|s| s.id == SHERPA_GIGAAM_V3_RNNT_RU.id)
                .and_then(|s| s.sherpa_mode),
            Some(SherpaMode::OfflineNemoTransducer)
        );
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
        assert_eq!(ru_mode, SherpaMode::OfflineNemoTransducer);
        assert_eq!(ru_dir, SHERPA_GIGAAM_V3_RNNT_RU.target_name);
    }

    #[test]
    fn known_sherpa_targets_include_gigaam() {
        let names = known_sherpa_target_names();
        assert!(names.contains(&SHERPA_OFFLINE_RU.target_name));
        assert!(names.contains(&SHERPA_GIGAAM_V3_CTC_RU.target_name));
        assert!(names.contains(&SHERPA_GIGAAM_V3_RNNT_RU.target_name));
    }

    #[test]
    fn infer_sherpa_mode_from_gigaam_ctc_path() {
        let path = "./models/sherpa-onnx-nemo-ctc-giga-am-v3-russian-2025-12-16";
        assert_eq!(
            infer_sherpa_mode_from_model_dir(path, SherpaMode::OfflineTransducer),
            SherpaMode::OfflineNemoCtc
        );
    }

    #[test]
    fn normalize_decoding_for_nemo_ctc() {
        let mut sherpa = SherpaConfig {
            mode: SherpaMode::OfflineNemoCtc,
            model_dir: "./models/sherpa-onnx-nemo-ctc-giga-am-v3-russian-2025-12-16".into(),
            decoding_method: "modified_beam_search".into(),
            ..SherpaConfig::default()
        };
        normalize_sherpa_decoding_for_mode(&mut sherpa);
        assert_eq!(sherpa.decoding_method, "greedy_search");
    }
}
