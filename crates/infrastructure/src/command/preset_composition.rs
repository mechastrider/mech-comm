use mech_comm_application::ports::PresetComposition;
use mech_comm_domain::{CommandNode, CommandSchema};

use super::{merge_nodes_with_system, merge_schemas_with_system};

#[derive(Debug, Default, Clone, Copy)]
pub struct InfrastructurePresetComposition;

impl PresetComposition for InfrastructurePresetComposition {
    fn merge_schemas(&self, preset: Vec<CommandSchema>) -> Vec<CommandSchema> {
        merge_schemas_with_system(preset)
    }

    fn merge_nodes(&self, preset: Vec<CommandNode>) -> Vec<CommandNode> {
        merge_nodes_with_system(preset)
    }
}
