use mech_comm_application::ports::ProfileComposition;
use mech_comm_domain::{CommandNode, CommandSchema};

use super::{merge_nodes_with_system, merge_schemas_with_system};

#[derive(Debug, Default, Clone, Copy)]
pub struct InfrastructureProfileComposition;

impl ProfileComposition for InfrastructureProfileComposition {
    fn merge_schemas(&self, profile: Vec<CommandSchema>) -> Vec<CommandSchema> {
        merge_schemas_with_system(profile)
    }

    fn merge_nodes(&self, profile: Vec<CommandNode>) -> Vec<CommandNode> {
        merge_nodes_with_system(profile)
    }
}
