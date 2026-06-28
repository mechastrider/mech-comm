use mech_comm_domain::{AppResult, CommandNode, CommandSchema};

pub trait ProfileRepository: Send + Sync {
    fn load_profile(&self, name: &str) -> AppResult<Vec<CommandSchema>>;
    fn list_profiles(&self) -> AppResult<Vec<String>>;
    fn save_profile(&self, name: &str, schemas: &[CommandSchema]) -> AppResult<()>;

    fn load_profile_nodes(&self, _name: &str) -> AppResult<Vec<CommandNode>> {
        Ok(Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mech_comm_domain::CommandAction;

    struct MockProfileRepository;

    impl ProfileRepository for MockProfileRepository {
        fn load_profile(&self, _name: &str) -> AppResult<Vec<CommandSchema>> {
            Ok(vec![])
        }

        fn list_profiles(&self) -> AppResult<Vec<String>> {
            Ok(vec!["default".into()])
        }

        fn save_profile(&self, _name: &str, _schemas: &[CommandSchema]) -> AppResult<()> {
            Ok(())
        }
    }

    fn assert_send_sync<T: Send + Sync>() {}

    #[test]
    fn mock_implements_trait() {
        let repo = MockProfileRepository;
        let profiles = repo.list_profiles().unwrap();
        assert_eq!(profiles, vec!["default".to_string()]);
        let loaded = repo.load_profile("default").unwrap();
        assert!(loaded.is_empty());

        let schema = CommandSchema::new(
            "fire",
            vec!["огонь".into()],
            CommandAction::key_press("f"),
            10,
            "Fire",
        )
        .unwrap();
        repo.save_profile("test", &[schema]).unwrap();
    }

    #[test]
    fn trait_is_send_sync() {
        assert_send_sync::<MockProfileRepository>();
    }
}
