//! Built-in system commands (same phrases and priority as Python `system_commands.py`).

use mech_comm_domain::{CommandAction, CommandNode, CommandSchema};

pub const SYSTEM_COMMAND_PRIORITY: u32 = 10_000;

/// One root-level leaf plus the matching flat schema for execution lookup.
#[derive(Debug, Clone)]
pub struct SystemCommandEntry {
    pub node: CommandNode,
    pub schema: CommandSchema,
}

fn entry(
    id: &str,
    phrases: &[&str],
    action_name: &str,
) -> Option<SystemCommandEntry> {
    let action = CommandAction::system_action(action_name).ok()?;
    let phrase_variations: Vec<String> = phrases.iter().map(|s| (*s).to_string()).collect();
    let node = CommandNode::leaf(
        id,
        phrase_variations.clone(),
        action.clone(),
        SYSTEM_COMMAND_PRIORITY,
        id.to_string(),
    )
    .ok()?;
    let schema = CommandSchema::new(
        id,
        phrase_variations,
        action,
        SYSTEM_COMMAND_PRIORITY,
        id.to_string(),
    )
    .ok()?;
    Some(SystemCommandEntry { node, schema })
}

/// All system commands to prepend before preset roots / flat schema list.
pub fn system_command_entries() -> Vec<SystemCommandEntry> {
    let mut out = Vec::with_capacity(3);
    if let Some(e) = entry(
        "disable mechcomm",
        &[
            "отключить голосовое управление",
            "отключить голосовой ввод",
            "отключить мехком",
            "выключить голосовое управление",
            "выключить голосовой ввод",
            "выключить мехком",
        ],
        "disable_mechcomm",
    ) {
        out.push(e);
    }
    if let Some(e) = entry(
        "enable mechcomm",
        &[
            "включить голосовое управление",
            "включить голосовой ввод",
            "включить мехком",
        ],
        "enable_mechcomm",
    ) {
        out.push(e);
    }
    if let Some(e) = entry(
        "disable microphone",
        &["выключить микрофон", "отключить микрофон"],
        "disable_microphone",
    ) {
        out.push(e);
    }
    out
}

/// Prepend system schemas (for `ExecuteCommandUseCase` / empty-tree flat index).
pub fn merge_schemas_with_system(mut base: Vec<CommandSchema>) -> Vec<CommandSchema> {
    let mut prefix: Vec<CommandSchema> = system_command_entries()
        .into_iter()
        .map(|e| e.schema)
        .collect();
    prefix.append(&mut base);
    prefix
}

/// Prepend system root leaves (for compound tree + top-level flat matching).
pub fn merge_nodes_with_system(mut base: Vec<CommandNode>) -> Vec<CommandNode> {
    let mut prefix: Vec<CommandNode> = system_command_entries()
        .into_iter()
        .map(|e| e.node)
        .collect();
    prefix.append(&mut base);
    prefix
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_entries_have_high_priority_and_three_ids() {
        let e = system_command_entries();
        assert_eq!(e.len(), 3);
        assert_eq!(e[0].schema.id, "disable mechcomm");
        assert_eq!(e[1].schema.id, "enable mechcomm");
        assert_eq!(e[2].schema.id, "disable microphone");
        for x in &e {
            assert_eq!(x.schema.priority, SYSTEM_COMMAND_PRIORITY);
        }
    }

    #[test]
    fn merge_prepends_system() {
        let base = vec![
            CommandSchema::new(
                "fire",
                vec!["огонь".into()],
                CommandAction::key_press("f"),
                1,
                "",
            )
            .unwrap(),
        ];
        let merged = merge_schemas_with_system(base);
        assert_eq!(merged.len(), 4);
        assert_eq!(merged[0].id, "disable mechcomm");
        assert_eq!(merged[3].id, "fire");
    }
}
