#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandAction {
    KeyPress { key: String },
    KeyHold { key: String, duration_ms: u64 },
    Combo { keys: Vec<String> },
    SystemAction { name: String },
}

impl CommandAction {
    pub fn key_press(key: impl Into<String>) -> Self {
        Self::KeyPress { key: key.into() }
    }

    pub fn key_hold(key: impl Into<String>, duration_ms: u64) -> Result<Self, CommandActionError> {
        let key = key.into();
        if key.is_empty() {
            return Err(CommandActionError::EmptyKey);
        }
        if duration_ms == 0 {
            return Err(CommandActionError::ZeroDuration);
        }
        Ok(Self::KeyHold { key, duration_ms })
    }

    pub fn combo(keys: Vec<String>) -> Result<Self, CommandActionError> {
        if keys.is_empty() {
            return Err(CommandActionError::EmptyCombo);
        }
        if keys.iter().any(|k| k.is_empty()) {
            return Err(CommandActionError::EmptyKey);
        }
        Ok(Self::Combo { keys })
    }

    pub fn system_action(name: impl Into<String>) -> Result<Self, CommandActionError> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(CommandActionError::EmptyActionName);
        }
        Ok(Self::SystemAction { name })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandActionError {
    EmptyKey,
    ZeroDuration,
    EmptyCombo,
    EmptyActionName,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CommandSchema {
    pub id: String,
    pub phrase_variations: Vec<String>,
    pub action: CommandAction,
    pub priority: u32,
    pub description: String,
}

impl CommandSchema {
    pub fn new(
        id: impl Into<String>,
        phrase_variations: Vec<String>,
        action: CommandAction,
        priority: u32,
        description: impl Into<String>,
    ) -> Result<Self, CommandSchemaError> {
        let id = id.into();
        if id.is_empty() {
            return Err(CommandSchemaError::EmptyId);
        }
        if phrase_variations.is_empty() {
            return Err(CommandSchemaError::NoPhraseVariations);
        }
        if phrase_variations.iter().any(|p| p.trim().is_empty()) {
            return Err(CommandSchemaError::EmptyPhraseVariation);
        }
        Ok(Self {
            id,
            phrase_variations,
            action,
            priority,
            description: description.into(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandSchemaError {
    EmptyId,
    NoPhraseVariations,
    EmptyPhraseVariation,
}

/// Hierarchical command definition (leaf, sequence, or one-of), matching prototype JSON presets.
#[derive(Debug, Clone, PartialEq)]
pub enum CommandNode {
    Leaf {
        id: String,
        phrase_variations: Vec<String>,
        action: CommandAction,
        priority: u32,
        description: String,
    },
    Sequence {
        id: String,
        children: Vec<CommandNode>,
    },
    OneOf {
        id: String,
        children: Vec<CommandNode>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandNodeError {
    EmptyId,
    NoPhraseVariations,
    EmptyPhraseVariation,
    EmptyChildren,
}

impl CommandNode {
    pub fn leaf(
        id: impl Into<String>,
        phrase_variations: Vec<String>,
        action: CommandAction,
        priority: u32,
        description: impl Into<String>,
    ) -> Result<Self, CommandNodeError> {
        let id = id.into();
        if id.is_empty() {
            return Err(CommandNodeError::EmptyId);
        }
        if phrase_variations.is_empty() {
            return Err(CommandNodeError::NoPhraseVariations);
        }
        if phrase_variations.iter().any(|p| p.trim().is_empty()) {
            return Err(CommandNodeError::EmptyPhraseVariation);
        }
        Ok(Self::Leaf {
            id,
            phrase_variations,
            action,
            priority,
            description: description.into(),
        })
    }

    pub fn sequence(
        id: impl Into<String>,
        children: Vec<CommandNode>,
    ) -> Result<Self, CommandNodeError> {
        let id = id.into();
        if id.is_empty() {
            return Err(CommandNodeError::EmptyId);
        }
        if children.is_empty() {
            return Err(CommandNodeError::EmptyChildren);
        }
        Ok(Self::Sequence { id, children })
    }

    pub fn one_of(
        id: impl Into<String>,
        children: Vec<CommandNode>,
    ) -> Result<Self, CommandNodeError> {
        let id = id.into();
        if id.is_empty() {
            return Err(CommandNodeError::EmptyId);
        }
        if children.is_empty() {
            return Err(CommandNodeError::EmptyChildren);
        }
        Ok(Self::OneOf { id, children })
    }

    pub fn id(&self) -> &str {
        match self {
            CommandNode::Leaf { id, .. } => id,
            CommandNode::Sequence { id, .. } => id,
            CommandNode::OneOf { id, .. } => id,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_hold_rejects_zero_duration() {
        let result = CommandAction::key_hold("a", 0);
        assert!(matches!(result, Err(CommandActionError::ZeroDuration)));
    }

    #[test]
    fn key_hold_rejects_empty_key() {
        let result = CommandAction::key_hold("", 100);
        assert!(matches!(result, Err(CommandActionError::EmptyKey)));
    }

    #[test]
    fn key_hold_accepts_valid() {
        let action = CommandAction::key_hold("a", 100).unwrap();
        assert_eq!(
            action,
            CommandAction::KeyHold {
                key: "a".into(),
                duration_ms: 100
            }
        );
    }

    #[test]
    fn combo_rejects_empty_vec() {
        let result = CommandAction::combo(vec![]);
        assert!(matches!(result, Err(CommandActionError::EmptyCombo)));
    }

    #[test]
    fn combo_rejects_empty_key_inside() {
        let result = CommandAction::combo(vec!["a".into(), "".into()]);
        assert!(matches!(result, Err(CommandActionError::EmptyKey)));
    }

    #[test]
    fn system_action_rejects_empty() {
        let result = CommandAction::system_action("");
        assert!(matches!(result, Err(CommandActionError::EmptyActionName)));
        let result = CommandAction::system_action("  ");
        assert!(matches!(result, Err(CommandActionError::EmptyActionName)));
    }

    #[test]
    fn schema_rejects_empty_id() {
        let result = CommandSchema::new(
            "",
            vec!["fire".into()],
            CommandAction::key_press("f"),
            0,
            "",
        );
        assert!(matches!(result, Err(CommandSchemaError::EmptyId)));
    }

    #[test]
    fn schema_rejects_no_phrases() {
        let result = CommandSchema::new("cmd1", vec![], CommandAction::key_press("f"), 0, "");
        assert!(matches!(
            result,
            Err(CommandSchemaError::NoPhraseVariations)
        ));
    }

    #[test]
    fn schema_rejects_empty_phrase() {
        let result = CommandSchema::new(
            "cmd1",
            vec!["fire".into(), "  ".into()],
            CommandAction::key_press("f"),
            0,
            "",
        );
        assert!(matches!(
            result,
            Err(CommandSchemaError::EmptyPhraseVariation)
        ));
    }

    #[test]
    fn schema_accepts_valid() {
        let schema = CommandSchema::new(
            "fire",
            vec!["огонь".into(), "стрелять".into()],
            CommandAction::key_press("f"),
            10,
            "Fire command",
        )
        .unwrap();
        assert_eq!(schema.id, "fire");
        assert_eq!(schema.priority, 10);
    }

    #[test]
    fn command_node_leaf_valid() {
        let n = CommandNode::leaf(
            "fire",
            vec!["огонь".into()],
            CommandAction::key_press("f"),
            1,
            "Fire",
        )
        .unwrap();
        assert_eq!(n.id(), "fire");
    }

    #[test]
    fn command_node_sequence_rejects_empty_children() {
        let r = CommandNode::sequence("s", vec![]);
        assert!(matches!(r, Err(CommandNodeError::EmptyChildren)));
    }

    #[test]
    fn command_node_nested_sequence_oneof() {
        let leaf1 = CommandNode::leaf(
            "a",
            vec!["всем".into()],
            CommandAction::key_press("f1"),
            1,
            "",
        )
        .unwrap();
        let leaf2 = CommandNode::leaf(
            "b",
            vec!["атакуй".into()],
            CommandAction::key_press("f2"),
            1,
            "",
        )
        .unwrap();
        let seq = CommandNode::sequence("order", vec![leaf1, leaf2]).unwrap();
        assert_eq!(seq.id(), "order");
    }
}
