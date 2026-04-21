use std::path::Path;
use std::sync::{Arc, Mutex};

use mech_comm_application::dto::{SttConfig, VadConfig};
use mech_comm_application::ports::{RiskySettingsExecutor, SttEngine, VoiceActivityDetector};
use mech_comm_domain::{AppError, AppResult};

use crate::FakeStt;

pub struct BootstrapRiskyExecutor {
    pub stt: Arc<Mutex<Box<dyn SttEngine>>>,
    pub vad: Arc<Mutex<Box<dyn VoiceActivityDetector>>>,
}

impl RiskySettingsExecutor for BootstrapRiskyExecutor {
    fn preflight_stt(&self, config: &SttConfig) -> AppResult<()> {
        #[cfg(not(feature = "vosk"))]
        {
            let _ = config;
            Ok(())
        }
        #[cfg(feature = "vosk")]
        {
            if config.model_path.trim().is_empty() {
                return Err(AppError::Stt {
                    msg: "STT model path is empty".into(),
                });
            }
            let p = Path::new(&config.model_path);
            if !p.exists() {
                return Err(AppError::Stt {
                    msg: format!("STT model path not found: {}", p.display()),
                });
            }
            Ok(())
        }
    }

    fn replace_stt_engine(&self, config: &SttConfig) -> AppResult<()> {
        let mut guard = self.stt.lock().map_err(|e| AppError::Other {
            message: format!("stt lock poisoned: {e}"),
        })?;
        #[cfg(feature = "vosk")]
        {
            match mech_comm_infrastructure::stt::VoskSttEngine::new(config) {
                Ok(engine) => {
                    *guard = Box::new(engine);
                    Ok(())
                }
                Err(e) => {
                    tracing::warn!(error = %e, "Vosk STT reload failed, using fake STT");
                    *guard = Box::new(FakeStt);
                    Ok(())
                }
            }
        }
        #[cfg(not(feature = "vosk"))]
        {
            let _ = config;
            tracing::warn!("Vosk feature not enabled, STT remains fake");
            *guard = Box::new(FakeStt);
            Ok(())
        }
    }

    fn preflight_vad(&self, config: &VadConfig) -> AppResult<()> {
        let Some(ref model_path) = config.model_path else {
            return Err(AppError::Vad {
                msg: "VAD model path not configured".into(),
            });
        };
        let p = Path::new(model_path);
        if !p.exists() {
            return Err(AppError::Vad {
                msg: format!("VAD model file not found: {}", p.display()),
            });
        }
        Ok(())
    }

    fn replace_vad_engine(&self, config: &VadConfig) -> AppResult<()> {
        let new_vad = mech_comm_infrastructure::vad::SileroVad::new(config)?;
        let mut guard = self.vad.lock().map_err(|e| AppError::Other {
            message: format!("vad lock poisoned: {e}"),
        })?;
        *guard = Box::new(new_vad);
        Ok(())
    }
}
