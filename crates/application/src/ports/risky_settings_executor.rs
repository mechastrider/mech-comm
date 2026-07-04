use mech_comm_domain::AppResult;

use crate::dto::{Language, SttConfig, VadConfig};

/// Runtime steps for applying settings that require reloading STT/VAD.
pub trait RiskySettingsExecutor: Send + Sync {
    fn preflight_stt(&self, config: &SttConfig) -> AppResult<()>;
    fn replace_stt_engine(&self, config: &SttConfig) -> AppResult<()>;
    fn preflight_vad(&self, config: &VadConfig) -> AppResult<()>;
    fn replace_vad_engine(&self, config: &VadConfig) -> AppResult<()>;

    /// Propagate the command language into runtime components (profile
    /// repository, analyzer) before engines are swapped. Default: no-op.
    fn apply_language(&self, _language: Language) {}
}

/// No-op executor for tests and minimal UI binaries.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoopRiskySettingsExecutor;

impl RiskySettingsExecutor for NoopRiskySettingsExecutor {
    fn preflight_stt(&self, _config: &SttConfig) -> AppResult<()> {
        Ok(())
    }

    fn replace_stt_engine(&self, _config: &SttConfig) -> AppResult<()> {
        Ok(())
    }

    fn preflight_vad(&self, _config: &VadConfig) -> AppResult<()> {
        Ok(())
    }

    fn replace_vad_engine(&self, _config: &VadConfig) -> AppResult<()> {
        Ok(())
    }
}
