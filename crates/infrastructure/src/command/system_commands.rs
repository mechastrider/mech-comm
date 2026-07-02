//! Built-in system commands.

use mech_comm_application::dto::Language;
use mech_comm_domain::{CommandAction, CommandDisplayMetadata, CommandNode, CommandSchema};

pub const SYSTEM_COMMAND_PRIORITY: u32 = 10_000;

/// One root-level leaf plus the matching flat schema for execution lookup.
#[derive(Debug, Clone)]
pub struct SystemCommandEntry {
    pub node: CommandNode,
    pub schema: CommandSchema,
}

struct SystemCommandSpec {
    id: &'static str,
    title: &'static str,
    description: &'static str,
    phrases: &'static [&'static str],
    action_name: &'static str,
}

/// System command ids and actions are language-neutral; only the spoken
/// phrases and display texts vary per language.
fn specs(language: Language) -> (&'static str, [SystemCommandSpec; 3]) {
    match language {
        Language::Ru => (
            "Системные команды",
            [
                SystemCommandSpec {
                    id: "mute comms",
                    title: "Заглушить связь",
                    description: "Отключает выполнение распознанных игровых команд.",
                    phrases: &["заглушить связь"],
                    action_name: "mute_comms",
                },
                SystemCommandSpec {
                    id: "unmute comms",
                    title: "Включить связь",
                    description: "Возобновляет выполнение распознанных игровых команд.",
                    phrases: &["включить связь"],
                    action_name: "unmute_comms",
                },
                SystemCommandSpec {
                    id: "disable microphone",
                    title: "Выключить микрофон",
                    description: "Останавливает прослушивание микрофона.",
                    phrases: &["выключить микрофон", "отключить микрофон"],
                    action_name: "disable_microphone",
                },
            ],
        ),
        Language::En => (
            "System commands",
            [
                SystemCommandSpec {
                    id: "mute comms",
                    title: "Mute comms",
                    description: "Stops executing recognized game commands.",
                    phrases: &["mute comms"],
                    action_name: "mute_comms",
                },
                SystemCommandSpec {
                    id: "unmute comms",
                    title: "Unmute comms",
                    description: "Resumes executing recognized game commands.",
                    phrases: &["unmute comms"],
                    action_name: "unmute_comms",
                },
                SystemCommandSpec {
                    id: "disable microphone",
                    title: "Disable microphone",
                    description: "Stops listening to the microphone.",
                    phrases: &["disable microphone", "microphone off"],
                    action_name: "disable_microphone",
                },
            ],
        ),
    }
}

fn entry(spec: &SystemCommandSpec, category: &str) -> Option<SystemCommandEntry> {
    let action = CommandAction::system_action(spec.action_name).ok()?;
    let phrase_variations: Vec<String> = spec.phrases.iter().map(|s| (*s).to_string()).collect();
    let node = CommandNode::leaf(
        spec.id,
        phrase_variations.clone(),
        action.clone(),
        SYSTEM_COMMAND_PRIORITY,
        spec.description,
    )
    .ok()?
    .with_display(CommandDisplayMetadata::new(
        Some(spec.title.to_string()),
        Some(spec.description.to_string()),
        Some(category.to_string()),
    ));
    let schema = CommandSchema::new(
        spec.id,
        phrase_variations,
        action,
        SYSTEM_COMMAND_PRIORITY,
        spec.description,
    )
    .ok()?;
    Some(SystemCommandEntry { node, schema })
}

/// All system commands to prepend before profile roots / flat schema list.
pub fn system_command_entries(language: Language) -> Vec<SystemCommandEntry> {
    let (category, specs) = specs(language);
    specs.iter().filter_map(|s| entry(s, category)).collect()
}

/// Prepend system schemas (for `ExecuteCommandUseCase` / empty-tree flat index).
pub fn merge_schemas_with_system(
    mut base: Vec<CommandSchema>,
    language: Language,
) -> Vec<CommandSchema> {
    let mut prefix: Vec<CommandSchema> = system_command_entries(language)
        .into_iter()
        .map(|e| e.schema)
        .collect();
    prefix.append(&mut base);
    prefix
}

/// Prepend system root leaves (for compound tree + top-level flat matching).
pub fn merge_nodes_with_system(mut base: Vec<CommandNode>, language: Language) -> Vec<CommandNode> {
    let mut prefix: Vec<CommandNode> = system_command_entries(language)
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
        let e = system_command_entries(Language::Ru);
        assert_eq!(e.len(), 3);
        assert_eq!(e[0].schema.id, "mute comms");
        assert_eq!(e[1].schema.id, "unmute comms");
        assert_eq!(e[2].schema.id, "disable microphone");
        for x in &e {
            assert_eq!(x.schema.priority, SYSTEM_COMMAND_PRIORITY);
            assert_eq!(
                x.node.display().category.as_deref(),
                Some("Системные команды")
            );
            assert!(x.node.display().title.is_some());
        }
    }

    #[test]
    fn languages_share_ids_and_actions_but_not_phrases() {
        let ru = system_command_entries(Language::Ru);
        let en = system_command_entries(Language::En);
        assert_eq!(ru.len(), en.len());
        for (r, e) in ru.iter().zip(en.iter()) {
            assert_eq!(r.schema.id, e.schema.id);
            assert_eq!(r.schema.action, e.schema.action);
            assert_ne!(r.schema.phrase_variations, e.schema.phrase_variations);
        }
        assert!(en[0]
            .schema
            .phrase_variations
            .contains(&"mute comms".to_string()));
    }

    #[test]
    fn merge_prepends_system() {
        let base = vec![CommandSchema::new(
            "fire",
            vec!["огонь".into()],
            CommandAction::key_press("f"),
            1,
            "",
        )
        .unwrap()];
        let merged = merge_schemas_with_system(base, Language::Ru);
        assert_eq!(merged.len(), 4);
        assert_eq!(merged[0].id, "mute comms");
        assert_eq!(merged[3].id, "fire");
    }
}
