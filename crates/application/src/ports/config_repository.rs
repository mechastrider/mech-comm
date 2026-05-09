use crate::dto::AppConfig;
use mech_comm_domain::AppResult;

pub trait ConfigRepository: Send + Sync {
    fn load(&self) -> AppResult<AppConfig>;
    fn save(&self, config: &AppConfig) -> AppResult<()>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dto::*;

    struct MockConfigRepository;

    impl ConfigRepository for MockConfigRepository {
        fn load(&self) -> AppResult<AppConfig> {
            Ok(AppConfig::default())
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
        assert_eq!(config.audio.sample_rate, 16000);
        repo.save(&config).unwrap();
    }

    #[test]
    fn trait_is_send_sync() {
        assert_send_sync::<MockConfigRepository>();
    }
}
