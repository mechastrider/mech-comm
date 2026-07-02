use mech_comm_domain::{AppResult, CommandNode, CommandSchema};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq)]
pub struct ProfileDefinition {
    pub title: Option<String>,
    pub commands: Vec<CommandNode>,
}

/// Lightweight profile listing entry for selection UIs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileSummary {
    pub id: String,
    pub title: Option<String>,
}

pub trait ProfileRepository: Send + Sync {
    fn load_profile(&self, name: &str) -> AppResult<Vec<CommandSchema>>;
    fn list_profiles(&self) -> AppResult<Vec<String>>;
    fn save_profile(&self, name: &str, schemas: &[CommandSchema]) -> AppResult<()>;

    fn load_profile_nodes(&self, _name: &str) -> AppResult<Vec<CommandNode>> {
        Ok(Vec::new())
    }

    fn load_profile_definition(&self, name: &str) -> AppResult<ProfileDefinition> {
        Ok(ProfileDefinition {
            title: None,
            commands: self.load_profile_nodes(name)?,
        })
    }

    /// Ids with human-readable titles; unreadable profiles are skipped.
    fn profile_summaries(&self) -> AppResult<Vec<ProfileSummary>> {
        let mut out = Vec::new();
        for id in self.list_profiles()? {
            let title = self
                .load_profile_definition(&id)
                .ok()
                .and_then(|def| def.title);
            out.push(ProfileSummary { id, title });
        }
        Ok(out)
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
