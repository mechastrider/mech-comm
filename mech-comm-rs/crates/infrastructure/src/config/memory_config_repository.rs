use std::sync::Mutex;

use mech_comm_application::dto::AppConfig;
use mech_comm_application::ports::ConfigRepository;
use mech_comm_domain::{AppError, AppResult};

/// In-memory config store for tests and minimal UI runs without a YAML file.
#[derive(Debug)]
pub struct MemoryConfigRepository {
    inner: Mutex<AppConfig>,
}

impl MemoryConfigRepository {
    pub fn new(initial: AppConfig) -> Self {
        Self {
            inner: Mutex::new(initial),
        }
    }
}

impl ConfigRepository for MemoryConfigRepository {
    fn load(&self) -> AppResult<AppConfig> {
        self.inner
            .lock()
            .map_err(|e| AppError::Config {
                msg: format!("memory config lock poisoned: {e}"),
            })
            .map(|g| g.clone())
    }

    fn save(&self, config: &AppConfig) -> AppResult<()> {
        let mut g = self.inner.lock().map_err(|e| AppError::Config {
            msg: format!("memory config lock poisoned: {e}"),
        })?;
        *g = config.clone();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mech_comm_application::dto::{KeyInputMode, KeyboardConfig};

    #[test]
    fn load_save_roundtrip() {
        let repo = MemoryConfigRepository::new(AppConfig::default());
        let mut c = repo.load().unwrap();
        c.keyboard = KeyboardConfig {
            mode: KeyInputMode::VK,
            default_delay_ms: 42,
            profile: None,
        };
        repo.save(&c).unwrap();
        let loaded = repo.load().unwrap();
        assert_eq!(loaded.keyboard.default_delay_ms, 42);
    }
}
