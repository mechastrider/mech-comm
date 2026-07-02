//! UI-facing state for in-app model downloads.

use serde::{Deserialize, Serialize};

use mech_comm_application::dto::{default_install_path, ModelDownloadSpec, SttEngineKind};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ModelDownloadPhaseDto {
    Connecting,
    Downloading,
    Extracting,
    Done,
    Failed,
}

impl ModelDownloadPhaseDto {
    pub fn is_active(self) -> bool {
        matches!(
            self,
            Self::Connecting | Self::Downloading | Self::Extracting
        )
    }
}

/// Progress of the single in-flight (or last finished) model download.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ModelDownloadDto {
    pub spec_id: String,
    pub phase: ModelDownloadPhaseDto,
    pub received: u64,
    pub total: Option<u64>,
    pub installed_path: Option<String>,
    pub error: Option<String>,
}

/// One downloadable model as offered to the wizard.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ModelDownloadOptionDto {
    pub id: String,
    pub engine: Option<SttEngineKind>,
    pub language: Option<String>,
    pub target_name: String,
    pub install_path: String,
    pub approx_bytes: u64,
}

impl From<&ModelDownloadSpec> for ModelDownloadOptionDto {
    fn from(spec: &ModelDownloadSpec) -> Self {
        Self {
            id: spec.id.to_string(),
            engine: spec.engine,
            language: spec.language.map(|l| l.code().to_string()),
            target_name: spec.target_name.to_string(),
            install_path: default_install_path(spec),
            approx_bytes: spec.approx_bytes,
        }
    }
}
