use mech_comm_domain::{CommandNode, CommandSchema};

use crate::command_grammar;

/// Merges profile data with built-in system commands and derives STT grammar phrases.
pub trait ProfileComposition: Send + Sync {
    fn merge_schemas(&self, profile: Vec<CommandSchema>) -> Vec<CommandSchema>;
    fn merge_nodes(&self, profile: Vec<CommandNode>) -> Vec<CommandNode>;
    fn grammar_phrases(&self, nodes: &[CommandNode]) -> Vec<String> {
        command_grammar::whole_command_phrases(nodes)
    }
}

/// Profile data only — no system-command prepend (demo / tests).
#[derive(Debug, Default, Clone, Copy)]
pub struct IdentityProfileComposition;

impl ProfileComposition for IdentityProfileComposition {
    fn merge_schemas(&self, profile: Vec<CommandSchema>) -> Vec<CommandSchema> {
        profile
    }

    fn merge_nodes(&self, profile: Vec<CommandNode>) -> Vec<CommandNode> {
        profile
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mech_comm_domain::CommandAction;

    #[test]
    fn identity_composition_passes_through_schemas() {
        let schema = CommandSchema::new(
            "fire",
            vec!["огонь".into()],
            CommandAction::key_press("f"),
            1,
            "",
        )
        .unwrap();
        let merged = IdentityProfileComposition.merge_schemas(vec![schema.clone()]);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].id, schema.id);
    }
}
