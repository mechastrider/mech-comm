use std::path::Path;
use std::sync::{Arc, Mutex};

use mech_comm_application::dto::{Language, LanguageHandle, SttConfig, SttEngineKind, VadConfig};
use mech_comm_application::ports::{RiskySettingsExecutor, SttEngine, VoiceActivityDetector};
use mech_comm_domain::{AppError, AppResult};

use crate::FakeStt;

pub struct BootstrapRiskyExecutor {
    pub stt: Arc<Mutex<Box<dyn SttEngine>>>,
    pub vad: Arc<Mutex<Box<dyn VoiceActivityDetector>>>,
    pub language: LanguageHandle,
}

impl RiskySettingsExecutor for BootstrapRiskyExecutor {
    fn apply_language(&self, language: Language) {
        self.language.set(language);
    }

    fn preflight_stt(&self, config: &SttConfig) -> AppResult<()> {
        match config.engine {
            SttEngineKind::Vosk => preflight_vosk(config),
            SttEngineKind::Sherpa => preflight_sherpa(config),
        }
    }

    fn replace_stt_engine(&self, config: &SttConfig) -> AppResult<()> {
        let mut guard = self.stt.lock().map_err(|e| AppError::Other {
            message: format!("stt lock poisoned: {e}"),
        })?;
        match create_stt_engine(config) {
            Ok(engine) => {
                *guard = engine;
                Ok(())
            }
            Err(e) => {
                tracing::error!(error = %e, engine = ?config.engine, "STT reload failed");
                *guard = Box::new(FakeStt);
                Err(e)
            }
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

fn preflight_vosk(config: &SttConfig) -> AppResult<()> {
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

fn preflight_sherpa(config: &SttConfig) -> AppResult<()> {
    #[cfg(not(feature = "sherpa"))]
    {
        let _ = config;
        Ok(())
    }
    #[cfg(feature = "sherpa")]
    {
        mech_comm_infrastructure::stt::validate_sherpa_model_dir(&config.sherpa)
    }
}

fn create_stt_engine(config: &SttConfig) -> AppResult<Box<dyn SttEngine>> {
    match config.engine {
        SttEngineKind::Vosk => create_vosk_engine(config),
        SttEngineKind::Sherpa => create_sherpa_engine(config),
    }
}

fn create_vosk_engine(config: &SttConfig) -> AppResult<Box<dyn SttEngine>> {
    #[cfg(not(feature = "vosk"))]
    {
        let _ = config;
        tracing::warn!("Vosk feature not enabled, STT remains fake");
        Ok(Box::new(FakeStt))
    }
    #[cfg(feature = "vosk")]
    {
        Ok(Box::new(mech_comm_infrastructure::stt::VoskSttEngine::new(
            config,
        )?))
    }
}

fn create_sherpa_engine(config: &SttConfig) -> AppResult<Box<dyn SttEngine>> {
    #[cfg(not(feature = "sherpa"))]
    {
        let _ = config;
        tracing::warn!("Sherpa feature not enabled, STT remains fake");
        Ok(Box::new(FakeStt))
    }
    #[cfg(feature = "sherpa")]
    {
        Ok(Box::new(
            mech_comm_infrastructure::stt::SherpaSttEngine::new(config)?,
        ))
    }
}
