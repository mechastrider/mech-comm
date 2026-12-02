use mech_comm_application::dto::Language;
use mech_comm_application::use_cases::LoadedProfileSnapshot;
use mech_comm_domain::{
    CommandAction, CommandDisplayMetadata, CommandNode, SubjectDirectiveDirective,
    SubjectDirectiveSubject,
};
use serde::{Deserialize, Serialize};

use crate::i18n::default_category;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandCatalogDto {
    pub profile_id: String,
    pub profile_title: String,
    pub groups: Vec<CommandCatalogGroupDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandCatalogGroupDto {
    pub id: String,
    pub title: String,
    pub entries: Vec<CommandCatalogEntryDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CommandCatalogEntryDto {
    Leaf {
        id: String,
        title: String,
        description: Option<String>,
        mod_name: Option<String>,
        phrases: Vec<String>,
        action: CommandActionDto,
    },
    Sequence {
        id: String,
        title: String,
        description: Option<String>,
        mod_name: Option<String>,
        children: Vec<CommandCatalogEntryDto>,
    },
    OneOf {
        id: String,
        title: String,
        description: Option<String>,
        mod_name: Option<String>,
        children: Vec<CommandCatalogEntryDto>,
    },
    SubjectDirective {
        id: String,
        title: String,
        description: Option<String>,
        mod_name: Option<String>,
        max_subjects: usize,
        subject_noise_words: Vec<String>,
        subjects: Vec<CommandCatalogSubjectDto>,
        directives: Vec<CommandCatalogDirectiveDto>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandCatalogSubjectDto {
    pub id: String,
    pub title: String,
    pub description: Option<String>,
    pub mod_name: Option<String>,
    pub phrases: Vec<String>,
    pub action: Option<CommandActionDto>,
    pub groups: Vec<String>,
    pub can_combine: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandCatalogDirectiveDto {
    pub id: String,
    pub title: String,
    pub description: Option<String>,
    pub mod_name: Option<String>,
    pub phrases: Vec<String>,
    pub action: CommandActionDto,
    pub allowed_subject_groups: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CommandActionDto {
    KeyPress { key: String },
    KeyHold { key: String, duration_ms: u64 },
    Combo { keys: Vec<String> },
    SystemAction { name: String },
}

impl From<&CommandAction> for CommandActionDto {
    fn from(action: &CommandAction) -> Self {
        match action {
            CommandAction::KeyPress { key } => Self::KeyPress { key: key.clone() },
            CommandAction::KeyHold { key, duration_ms } => Self::KeyHold {
                key: key.clone(),
                duration_ms: *duration_ms,
            },
            CommandAction::Combo { keys } => Self::Combo { keys: keys.clone() },
            CommandAction::SystemAction { name } => Self::SystemAction { name: name.clone() },
        }
    }
}

pub fn build_command_catalog(
    snapshot: &LoadedProfileSnapshot,
    lang: Language,
) -> CommandCatalogDto {
    let mut groups: Vec<CommandCatalogGroupDto> = Vec::new();

    for node in &snapshot.command_nodes {
        let category = node
            .display()
            .category
            .as_deref()
            .unwrap_or(default_category(lang));
        let entry = entry_from_node(node);
        if let Some(group) = groups.iter_mut().find(|group| group.id == category) {
            group.entries.push(entry);
        } else {
            groups.push(CommandCatalogGroupDto {
                id: category.to_string(),
                title: category.to_string(),
                entries: vec![entry],
            });
        }
    }

    CommandCatalogDto {
        profile_id: snapshot.name.clone(),
        profile_title: snapshot
            .title
            .clone()
            .unwrap_or_else(|| normalize_id(&snapshot.name)),
        groups,
    }
}

fn entry_from_node(node: &CommandNode) -> CommandCatalogEntryDto {
    match node {
        CommandNode::Leaf {
            id,
            phrase_variations,
            action,
            display,
            ..
        } => CommandCatalogEntryDto::Leaf {
            id: id.clone(),
            title: display_title(display, id),
            description: display.description.clone(),
            mod_name: display.mod_name.clone(),
            phrases: phrase_variations.clone(),
            action: action.into(),
        },
        CommandNode::Sequence {
            id,
            children,
            display,
        } => CommandCatalogEntryDto::Sequence {
            id: id.clone(),
            title: display_title(display, id),
            description: display.description.clone(),
            mod_name: display.mod_name.clone(),
            children: children.iter().map(entry_from_node).collect(),
        },
        CommandNode::OneOf {
            id,
            children,
            display,
        } => CommandCatalogEntryDto::OneOf {
            id: id.clone(),
            title: display_title(display, id),
            description: display.description.clone(),
            mod_name: display.mod_name.clone(),
            children: children.iter().map(entry_from_node).collect(),
        },
        CommandNode::SubjectDirective {
            id,
            max_subjects,
            subject_noise_words,
            subjects,
            directives,
            display,
        } => CommandCatalogEntryDto::SubjectDirective {
            id: id.clone(),
            title: display_title(display, id),
            description: display.description.clone(),
            mod_name: display.mod_name.clone(),
            max_subjects: *max_subjects,
            subject_noise_words: subject_noise_words.clone(),
            subjects: subjects.iter().map(subject_from_domain).collect(),
            directives: directives.iter().map(directive_from_domain).collect(),
        },
    }
}

fn subject_from_domain(subject: &SubjectDirectiveSubject) -> CommandCatalogSubjectDto {
    CommandCatalogSubjectDto {
        id: subject.id.clone(),
        title: display_title(&subject.display, &subject.id),
        description: subject.display.description.clone(),
        mod_name: subject.display.mod_name.clone(),
        phrases: subject.phrase_variations.clone(),
        action: subject.action.as_ref().map(Into::into),
        groups: subject.groups.clone(),
        can_combine: subject.can_combine,
    }
}

fn directive_from_domain(directive: &SubjectDirectiveDirective) -> CommandCatalogDirectiveDto {
    CommandCatalogDirectiveDto {
        id: directive.id.clone(),
        title: display_title(&directive.display, &directive.id),
        description: directive.display.description.clone(),
        mod_name: directive.display.mod_name.clone(),
        phrases: directive.phrase_variations.clone(),
        action: (&directive.action).into(),
        allowed_subject_groups: directive.allowed_subject_groups.clone(),
    }
}

fn display_title(display: &CommandDisplayMetadata, id: &str) -> String {
    display.title.clone().unwrap_or_else(|| normalize_id(id))
}

fn normalize_id(id: &str) -> String {
    let normalized = id.replace(['_', '-'], " ");
    let normalized = normalized.trim();
    let mut chars = normalized.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    first.to_uppercase().chain(chars).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_command_catalog_en(snapshot: &LoadedProfileSnapshot) -> CommandCatalogDto {
        build_command_catalog(snapshot, Language::En)
    }

    fn display(title: &str, category: &str) -> CommandDisplayMetadata {
        CommandDisplayMetadata::new(
            Some(title.to_string()),
            Some(format!("Описание: {title}")),
            Some(category.to_string()),
        )
    }

    #[test]
    fn builds_all_node_kinds_without_expanding_combinations() {
        let leaf = CommandNode::leaf(
            "cancel_order",
            vec!["отмена".into(), "отбой".into()],
            CommandAction::key_press("f5"),
            1,
            "",
        )
        .unwrap()
        .with_display(display("Отмена", "Приказы"));
        let choice = CommandNode::one_of("choice", vec![leaf.clone()])
            .unwrap()
            .with_display(display("Выбор", "Составные"));
        let sequence = CommandNode::sequence("sequence", vec![choice])
            .unwrap()
            .with_display(display("Последовательность", "Составные"));
        let subject = SubjectDirectiveSubject::new(
            "alpha",
            vec!["альфа".into()],
            Some(CommandAction::key_press("f2")),
            1,
            "",
            vec!["lancemate".into()],
            true,
        )
        .unwrap()
        .with_display(display("Альфа", "Приказы"));
        let directive = SubjectDirectiveDirective::new(
            "attack",
            vec!["атакуй".into(), "открой огонь".into()],
            CommandAction::key_press("f1"),
            1,
            "",
            vec!["lancemate".into()],
        )
        .unwrap()
        .with_display(display("Атаковать", "Приказы"));
        let orders = CommandNode::subject_directive(
            "orders",
            3,
            vec!["и".into()],
            vec![subject],
            vec![directive],
        )
        .unwrap()
        .with_display(display("Приказы", "Приказы"));

        let catalog = build_command_catalog_en(&LoadedProfileSnapshot {
            name: "mw5_test".into(),
            title: Some("MW5 Test".into()),
            command_nodes: vec![leaf, sequence, orders],
        });

        assert_eq!(catalog.profile_title, "MW5 Test");
        assert_eq!(catalog.groups.len(), 2);
        assert_eq!(catalog.groups[0].title, "Приказы");
        assert_eq!(catalog.groups[1].title, "Составные");
        let CommandCatalogEntryDto::SubjectDirective {
            subjects,
            directives,
            ..
        } = &catalog.groups[0].entries[1]
        else {
            panic!("subject directive expected");
        };
        assert_eq!(subjects.len(), 1);
        assert_eq!(directives.len(), 1);
        assert_eq!(directives[0].phrases.len(), 2);
    }

    #[test]
    fn uses_fallbacks_and_round_trips_json() {
        let node = CommandNode::leaf(
            "night_vision",
            vec!["ночное видение".into()],
            CommandAction::key_hold("n", 250).unwrap(),
            0,
            "",
        )
        .unwrap();
        let catalog = build_command_catalog_en(&LoadedProfileSnapshot {
            name: "legacy_profile".into(),
            title: None,
            command_nodes: vec![node],
        });

        assert_eq!(catalog.profile_title, "Legacy profile");
        assert_eq!(catalog.groups[0].title, default_category(Language::En));
        let CommandCatalogEntryDto::Leaf { title, .. } = &catalog.groups[0].entries[0] else {
            panic!("leaf expected");
        };
        assert_eq!(title, "Night vision");

        let json = serde_json::to_string(&catalog).unwrap();
        let decoded: CommandCatalogDto = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, catalog);
    }

    #[test]
    fn preserves_merged_system_group_before_profile_groups() {
        let system = CommandNode::leaf(
            "mute comms",
            vec!["заглушить связь".into()],
            CommandAction::system_action("mute_comms").unwrap(),
            10_000,
            "",
        )
        .unwrap()
        .with_display(display("Заглушить связь", "Системные команды"));
        let profile = CommandNode::leaf(
            "light",
            vec!["переключить фонари".into()],
            CommandAction::key_press("l"),
            0,
            "",
        )
        .unwrap()
        .with_display(display("Фонари", "Системы меха"));

        let catalog = build_command_catalog_en(&LoadedProfileSnapshot {
            name: "mw5".into(),
            title: None,
            command_nodes: vec![system, profile],
        });

        assert_eq!(catalog.groups[0].title, "Системные команды");
        assert_eq!(catalog.groups[1].title, "Системы меха");
    }
}
