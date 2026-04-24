use mech_comm_domain::CommandAction;

#[derive(Debug, Clone, PartialEq)]
pub struct CommandExecution {
    pub schema_id: String,
    pub action: CommandAction,
    pub success: bool,
}
