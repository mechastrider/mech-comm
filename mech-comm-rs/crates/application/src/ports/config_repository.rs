use mech_comm_domain::AppResult;

pub struct AppConfig {
    pub audio_device_id: Option<u32>,
    pub sample_rate: u32,
    pub vad_sensitivity: f32,
    pub command_preset: String,
}

pub trait ConfigRepository: Send + Sync {
    fn load(&self) -> AppResult<AppConfig>;
    fn save(&self, config: &AppConfig) -> AppResult<()>;
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockConfigRepository;

    impl ConfigRepository for MockConfigRepository {
        fn load(&self) -> AppResult<AppConfig> {
            Ok(AppConfig {
                audio_device_id: None,
                sample_rate: 16000,
                vad_sensitivity: 0.5,
                command_preset: "default".into(),
            })
        }

        fn save(&self, _config: &AppConfig) -> AppResult<()> {
            Ok(())
        }
    }

    fn assert_send_sync<T: Send + Sync>() {}

    #[test]
    fn mock_implements_trait() {
        let repo = MockConfigRepository;
        let config = repo.load().unwrap();
        assert_eq!(config.sample_rate, 16000);
        repo.save(&config).unwrap();
    }

    #[test]
    fn trait_is_send_sync() {
        assert_send_sync::<MockConfigRepository>();
    }
}
