use mech_comm_application::dto::LanguageHandle;
use mech_comm_application::ports::ProfileComposition;
use mech_comm_domain::{CommandNode, CommandSchema};

use super::{merge_nodes_with_system, merge_schemas_with_system};

#[derive(Debug, Default, Clone)]
pub struct InfrastructureProfileComposition {
    language: LanguageHandle,
}

impl InfrastructureProfileComposition {
    pub fn with_language(language: LanguageHandle) -> Self {
        Self { language }
    }
}

impl ProfileComposition for InfrastructureProfileComposition {
    fn merge_schemas(&self, profile: Vec<CommandSchema>) -> Vec<CommandSchema> {
        merge_schemas_with_system(profile, self.language.get())
    }

    fn merge_nodes(&self, profile: Vec<CommandNode>) -> Vec<CommandNode> {
        merge_nodes_with_system(profile, self.language.get())
    }
}
