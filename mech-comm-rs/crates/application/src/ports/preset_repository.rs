use mech_comm_domain::{AppResult, CommandNode, CommandSchema};

pub trait PresetRepository: Send + Sync {
    fn load_preset(&self, name: &str) -> AppResult<Vec<CommandSchema>>;
    fn list_presets(&self) -> AppResult<Vec<String>>;
    fn save_preset(&self, name: &str, schemas: &[CommandSchema]) -> AppResult<()>;

    fn load_preset_nodes(&self, _name: &str) -> AppResult<Vec<CommandNode>> {
        Ok(Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mech_comm_domain::CommandAction;

    struct MockPresetRepository;

    impl PresetRepository for MockPresetRepository {
        fn load_preset(&self, _name: &str) -> AppResult<Vec<CommandSchema>> {
            Ok(vec![])
        }

        fn list_presets(&self) -> AppResult<Vec<String>> {
            Ok(vec!["default".into()])
        }

        fn save_preset(&self, _name: &str, _schemas: &[CommandSchema]) -> AppResult<()> {
            Ok(())
        }
    }

    fn assert_send_sync<T: Send + Sync>() {}

    #[test]
    fn mock_implements_trait() {
        let repo = MockPresetRepository;
        let presets = repo.list_presets().unwrap();
        assert_eq!(presets, vec!["default".to_string()]);
        let loaded = repo.load_preset("default").unwrap();
        assert!(loaded.is_empty());

        let schema = CommandSchema::new(
            "fire",
            vec!["огонь".into()],
            CommandAction::key_press("f"),
            10,
            "Fire",
        )
        .unwrap();
        repo.save_preset("test", &[schema]).unwrap();
    }

    #[test]
    fn trait_is_send_sync() {
        assert_send_sync::<MockPresetRepository>();
    }
}
