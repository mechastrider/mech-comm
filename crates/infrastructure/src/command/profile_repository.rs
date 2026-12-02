use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use mech_comm_application::dto::{Language, LanguageHandle};
use mech_comm_application::ports::profile_repository::{ProfileDefinition, ProfileRepository};
use mech_comm_domain::{
    AppError, AppResult, CommandAction, CommandDisplayMetadata, CommandNode, CommandNodeError,
    CommandSchema, SubjectDirectiveDirective, SubjectDirectiveSubject,
};
use serde::{Deserialize, Serialize};
use tracing;

pub struct JsonProfileRepository {
    profiles_dir: PathBuf,
    language: LanguageHandle,
}

impl JsonProfileRepository {
    pub fn new(profiles_dir: impl Into<PathBuf>) -> Self {
        Self::with_language(profiles_dir, LanguageHandle::default())
    }

    pub fn with_language(profiles_dir: impl Into<PathBuf>, language: LanguageHandle) -> Self {
        Self {
            profiles_dir: profiles_dir.into(),
            language,
        }
    }

    pub fn with_default_dir() -> Self {
        Self::new("./profiles")
    }

    pub fn with_default_dir_and_language(language: LanguageHandle) -> Self {
        Self::with_language("./profiles", language)
    }

    /// Resolve a language-neutral profile id to a concrete file:
    /// exact `{name}.json` (legacy/user files) wins, then the current
    /// language variant, then any other language as a fallback.
    fn profile_path(&self, name: &str) -> PathBuf {
        let exact = self.profiles_dir.join(format!("{name}.json"));
        if exact.exists() {
            return exact;
        }
        let current = self.localized_path(name, self.language.get());
        if current.exists() {
            return current;
        }
        for lang in Language::ALL {
            let candidate = self.localized_path(name, lang);
            if candidate.exists() {
                return candidate;
            }
        }
        current
    }

    fn localized_path(&self, name: &str, lang: Language) -> PathBuf {
        self.profiles_dir
            .join(format!("{name}.{}.json", lang.code()))
    }

    /// Strip a trailing `.{lang}` from a file stem, if it is a known code.
    fn neutral_id(stem: &str) -> &str {
        if let Some((base, suffix)) = stem.rsplit_once('.') {
            if Language::from_code(suffix).is_some() {
                return base;
            }
        }
        stem
    }

    fn load_file(&self, path: &Path) -> AppResult<ProfileFile> {
        let content = fs::read_to_string(path).map_err(|e| AppError::Profile {
            msg: format!("failed to read {}: {e}", path.display()),
        })?;
        let profile: ProfileFile =
            serde_json::from_str(&content).map_err(|e| AppError::Profile {
                msg: format!("failed to parse {}: {e}", path.display()),
            })?;
        Self::validate_unique_ids(&profile)?;
        Ok(profile)
    }

    fn validate_unique_ids(profile: &ProfileFile) -> AppResult<()> {
        fn visit<'a>(
            node: &'a RawCommandNode,
            path: String,
            seen: &mut HashMap<&'a str, String>,
        ) -> AppResult<()> {
            if let Some(prev_path) = seen.get(node.name.as_str()) {
                return Err(AppError::Profile {
                    msg: format!(
                        "duplicate command id '{}' found at '{}' (already used at '{}')",
                        node.name, path, prev_path
                    ),
                });
            }
            seen.insert(node.name.as_str(), path.clone());

            for (idx, child) in node.commands.iter().enumerate() {
                visit(child, format!("{path}.commands[{idx}]"), seen)?;
            }
            for (idx, child) in node.subjects.iter().enumerate() {
                visit(child, format!("{path}.subjects[{idx}]"), seen)?;
            }
            for (idx, child) in node.directives.iter().enumerate() {
                visit(child, format!("{path}.directives[{idx}]"), seen)?;
            }
            Ok(())
        }

        let mut seen: HashMap<&str, String> = HashMap::new();
        for (idx, node) in profile.commands.iter().enumerate() {
            visit(node, format!("commands[{idx}]"), &mut seen)?;
        }
        Ok(())
    }

    fn extract_leaf_commands(commands: &[RawCommandNode]) -> Vec<CommandSchema> {
        let mut result = Vec::new();
        for node in commands {
            Self::collect_leaves(node, &mut result);
        }
        result
    }

    fn collect_leaves(node: &RawCommandNode, out: &mut Vec<CommandSchema>) {
        if let Some(node_type) = &node.node_type {
            match node_type.as_str() {
                "sequence" | "oneOf" => {
                    for child in &node.commands {
                        Self::collect_leaves(child, out);
                    }
                    return;
                }
                "subjectDirective" | "subject_directive" => {
                    for subject in &node.subjects {
                        if subject.action.is_some() {
                            Self::collect_leaves(subject, out);
                        }
                    }
                    for child in &node.directives {
                        Self::collect_leaves(child, out);
                    }
                    return;
                }
                _ => {
                    tracing::warn!(
                        node_type = %node_type,
                        name = %node.name,
                        "unknown node type, treating as leaf"
                    );
                }
            }
        }
        if let Some(schema) = Self::try_convert_leaf(node) {
            out.push(schema);
        }
    }

    fn node_type_or_command(raw: &RawCommandNode) -> &str {
        raw.node_type.as_deref().unwrap_or("command")
    }

    fn display_metadata(
        node: &RawCommandNode,
        parent: Option<&CommandDisplayMetadata>,
    ) -> CommandDisplayMetadata {
        let mut display = CommandDisplayMetadata::new(
            node.title.clone(),
            node.description.clone(),
            node.category
                .clone()
                .or_else(|| parent.and_then(|p| p.category.clone())),
        );
        display.mod_name = node
            .mod_name
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .or_else(|| parent.and_then(|p| p.mod_name.clone()));
        display
    }

    fn parse_command_node(
        node: &RawCommandNode,
        parent: Option<&CommandDisplayMetadata>,
    ) -> AppResult<CommandNode> {
        match Self::node_type_or_command(node) {
            "sequence" => Self::parse_sequence(node, parent),
            "oneOf" => Self::parse_one_of(node, parent),
            "subjectDirective" | "subject_directive" => Self::parse_subject_directive(node, parent),
            "command" => Self::parse_leaf_node(node, parent),
            other => {
                tracing::warn!(
                    name = %node.name,
                    node_type = %other,
                    "unknown command node type, attempting leaf parse"
                );
                Self::parse_leaf_node(node, parent)
            }
        }
    }

    fn parse_sequence(
        node: &RawCommandNode,
        parent: Option<&CommandDisplayMetadata>,
    ) -> AppResult<CommandNode> {
        if node.commands.is_empty() {
            return Err(AppError::Profile {
                msg: format!(
                    "sequence command '{}' must have a non-empty 'commands' array",
                    node.name
                ),
            });
        }
        let display = Self::display_metadata(node, parent);
        let mut children = Vec::with_capacity(node.commands.len());
        for child in &node.commands {
            children.push(Self::parse_command_node(child, Some(&display))?);
        }
        CommandNode::sequence(&node.name, children)
            .map(|node| node.with_display(display))
            .map_err(Self::node_err)
    }

    fn parse_one_of(
        node: &RawCommandNode,
        parent: Option<&CommandDisplayMetadata>,
    ) -> AppResult<CommandNode> {
        if node.commands.is_empty() {
            return Err(AppError::Profile {
                msg: format!(
                    "oneOf command '{}' must have a non-empty 'commands' array",
                    node.name
                ),
            });
        }
        let display = Self::display_metadata(node, parent);
        let mut children = Vec::with_capacity(node.commands.len());
        for child in &node.commands {
            children.push(Self::parse_command_node(child, Some(&display))?);
        }
        CommandNode::one_of(&node.name, children)
            .map(|node| node.with_display(display))
            .map_err(Self::node_err)
    }

    fn parse_leaf_node(
        node: &RawCommandNode,
        parent: Option<&CommandDisplayMetadata>,
    ) -> AppResult<CommandNode> {
        let action = match &node.action {
            Some(a) => Self::json_action_to_domain(a)?,
            None => {
                return Err(AppError::Profile {
                    msg: format!("command '{}' is missing action", node.name),
                });
            }
        };
        CommandNode::leaf(
            &node.name,
            node.phrase_variations.clone(),
            action,
            node.priority.unwrap_or(0),
            node.description.clone().unwrap_or_default(),
        )
        .map(|parsed| parsed.with_display(Self::display_metadata(node, parent)))
        .map_err(Self::node_err)
    }

    fn parse_subject_directive(
        node: &RawCommandNode,
        parent: Option<&CommandDisplayMetadata>,
    ) -> AppResult<CommandNode> {
        let display = Self::display_metadata(node, parent);
        let mut subjects = Vec::with_capacity(node.subjects.len());
        for subject in &node.subjects {
            subjects.push(Self::parse_subject_directive_subject(
                subject,
                Some(&display),
            )?);
        }

        let mut directives = Vec::with_capacity(node.directives.len());
        for directive in &node.directives {
            directives.push(Self::parse_subject_directive_directive(
                directive,
                Some(&display),
            )?);
        }

        CommandNode::subject_directive(
            &node.name,
            node.max_subjects.unwrap_or(1),
            node.subject_noise_words.clone(),
            subjects,
            directives,
        )
        .map(|parsed| parsed.with_display(display))
        .map_err(Self::node_err)
    }

    fn parse_subject_directive_subject(
        node: &RawCommandNode,
        parent: Option<&CommandDisplayMetadata>,
    ) -> AppResult<SubjectDirectiveSubject> {
        let action = node
            .action
            .as_ref()
            .map(Self::json_action_to_domain)
            .transpose()?;

        SubjectDirectiveSubject::new(
            &node.name,
            node.phrase_variations.clone(),
            action,
            node.priority.unwrap_or(0),
            node.description.clone().unwrap_or_default(),
            node.groups.clone(),
            node.can_combine.unwrap_or(false),
        )
        .map(|parsed| parsed.with_display(Self::display_metadata(node, parent)))
        .map_err(Self::node_err)
    }

    fn parse_subject_directive_directive(
        node: &RawCommandNode,
        parent: Option<&CommandDisplayMetadata>,
    ) -> AppResult<SubjectDirectiveDirective> {
        let action = node.action.as_ref().ok_or_else(|| AppError::Profile {
            msg: format!(
                "subjectDirective directive '{}' is missing action",
                node.name
            ),
        })?;

        SubjectDirectiveDirective::new(
            &node.name,
            node.phrase_variations.clone(),
            Self::json_action_to_domain(action)?,
            node.priority.unwrap_or(0),
            node.description.clone().unwrap_or_default(),
            node.allowed_subject_groups.clone(),
        )
        .map(|parsed| parsed.with_display(Self::display_metadata(node, parent)))
        .map_err(Self::node_err)
    }

    fn node_err(e: CommandNodeError) -> AppError {
        AppError::Profile {
            msg: format!("invalid command node: {e:?}"),
        }
    }

    fn json_action_to_domain(action: &JsonAction) -> AppResult<CommandAction> {
        match action {
            JsonAction::KeyPress { key } => Ok(CommandAction::key_press(key)),
            JsonAction::KeyHold { key, duration_ms } => CommandAction::key_hold(key, *duration_ms)
                .map_err(|e| AppError::Profile {
                    msg: format!("invalid key_hold action: {e:?}"),
                }),
            JsonAction::Combo { keys } => {
                CommandAction::combo(keys.clone()).map_err(|e| AppError::Profile {
                    msg: format!("invalid combo action: {e:?}"),
                })
            }
            JsonAction::SystemAction { name } => {
                CommandAction::system_action(name).map_err(|e| AppError::Profile {
                    msg: format!("invalid system_action: {e:?}"),
                })
            }
        }
    }

    fn try_convert_leaf(node: &RawCommandNode) -> Option<CommandSchema> {
        let action = match &node.action {
            Some(JsonAction::KeyPress { key }) => CommandAction::key_press(key),
            Some(JsonAction::KeyHold { key, duration_ms }) => {
                CommandAction::key_hold(key, *duration_ms).ok()?
            }
            Some(JsonAction::Combo { keys }) => CommandAction::combo(keys.clone()).ok()?,
            Some(JsonAction::SystemAction { name }) => CommandAction::system_action(name).ok()?,
            None => {
                tracing::warn!(
                    name = %node.name,
                    "skipping command without action"
                );
                return None;
            }
        };

        CommandSchema::new(
            &node.name,
            node.phrase_variations.clone(),
            action,
            node.priority.unwrap_or(0),
            node.description.clone().unwrap_or_default(),
        )
        .ok()
    }
}

impl ProfileRepository for JsonProfileRepository {
    fn load_profile_nodes(&self, name: &str) -> AppResult<Vec<CommandNode>> {
        Ok(self.load_profile_definition(name)?.commands)
    }

    fn load_profile_definition(&self, name: &str) -> AppResult<ProfileDefinition> {
        let path = self.profile_path(name);
        let profile = self.load_file(&path)?;
        let mut roots = Vec::with_capacity(profile.commands.len());
        for node in &profile.commands {
            roots.push(Self::parse_command_node(node, None)?);
        }
        Ok(ProfileDefinition {
            title: profile.title,
            commands: roots,
        })
    }

    fn load_profile(&self, name: &str) -> AppResult<Vec<CommandSchema>> {
        let path = self.profile_path(name);
        let profile = self.load_file(&path)?;
        Ok(Self::extract_leaf_commands(&profile.commands))
    }

    fn list_profiles(&self) -> AppResult<Vec<String>> {
        if !self.profiles_dir.exists() {
            return Ok(Vec::new());
        }
        let mut names = std::collections::BTreeSet::new();
        let entries = fs::read_dir(&self.profiles_dir).map_err(|e| AppError::Profile {
            msg: format!(
                "failed to read profiles directory {}: {e}",
                self.profiles_dir.display()
            ),
        })?;
        for entry in entries {
            let entry = entry.map_err(|e| AppError::Profile {
                msg: format!("failed to read directory entry: {e}"),
            })?;
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("json") {
                if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                    names.insert(Self::neutral_id(stem).to_string());
                }
            }
        }
        Ok(names.into_iter().collect())
    }

    fn save_profile(&self, name: &str, schemas: &[CommandSchema]) -> AppResult<()> {
        if !self.profiles_dir.exists() {
            fs::create_dir_all(&self.profiles_dir).map_err(|e| AppError::Profile {
                msg: format!(
                    "failed to create profiles directory {}: {e}",
                    self.profiles_dir.display()
                ),
            })?;
        }

        let leaves: Vec<RawCommandNode> = schemas
            .iter()
            .map(|s| RawCommandNode {
                name: s.id.clone(),
                title: None,
                description: (!s.description.trim().is_empty()).then(|| s.description.clone()),
                category: None,
                mod_name: None,
                phrase_variations: s.phrase_variations.clone(),
                priority: Some(s.priority),
                action: Some(s.action.clone().into()),
                node_type: None,
                commands: Vec::new(),
                max_subjects: None,
                subject_noise_words: Vec::new(),
                subjects: Vec::new(),
                directives: Vec::new(),
                groups: Vec::new(),
                can_combine: None,
                allowed_subject_groups: Vec::new(),
            })
            .collect();

        let profile = ProfileFile {
            title: Some(name.to_string()),
            commands: leaves,
        };

        let json = serde_json::to_string_pretty(&profile).map_err(|e| AppError::Profile {
            msg: format!("failed to serialize profile '{name}': {e}"),
        })?;

        let legacy = self.profiles_dir.join(format!("{name}.json"));
        let target_path = if legacy.exists() {
            legacy
        } else {
            self.localized_path(name, self.language.get())
        };
        let tmp_path = target_path.with_extension("json.tmp");

        fs::write(&tmp_path, &json).map_err(|e| AppError::Profile {
            msg: format!("failed to write tmp file {}: {e}", tmp_path.display()),
        })?;

        fs::rename(&tmp_path, &target_path).map_err(|e| {
            let _ = fs::remove_file(&tmp_path);
            AppError::Profile {
                msg: format!(
                    "failed to rename {} to {}: {e}",
                    tmp_path.display(),
                    target_path.display()
                ),
            }
        })?;

        Ok(())
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct ProfileFile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    commands: Vec<RawCommandNode>,
}

#[derive(Debug, Serialize, Deserialize)]
struct RawCommandNode {
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    category: Option<String>,
    #[serde(rename = "mod", default, skip_serializing_if = "Option::is_none")]
    mod_name: Option<String>,
    #[serde(default)]
    phrase_variations: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    priority: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    action: Option<JsonAction>,
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    node_type: Option<String>,
    #[serde(default)]
    commands: Vec<RawCommandNode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    max_subjects: Option<usize>,
    #[serde(default)]
    subject_noise_words: Vec<String>,
    #[serde(default)]
    subjects: Vec<RawCommandNode>,
    #[serde(default)]
    directives: Vec<RawCommandNode>,
    #[serde(default)]
    groups: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    can_combine: Option<bool>,
    #[serde(default)]
    allowed_subject_groups: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum JsonAction {
    KeyPress { key: String },
    KeyHold { key: String, duration_ms: u64 },
    Combo { keys: Vec<String> },
    SystemAction { name: String },
}

impl From<CommandAction> for JsonAction {
    fn from(action: CommandAction) -> Self {
        match action {
            CommandAction::KeyPress { key } => JsonAction::KeyPress { key },
            CommandAction::KeyHold { key, duration_ms } => JsonAction::KeyHold { key, duration_ms },
            CommandAction::Combo { keys } => JsonAction::Combo { keys },
            CommandAction::SystemAction { name } => JsonAction::SystemAction { name },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mech_comm_domain::{CommandAction, CommandNode};

    fn setup_tmp_dir() -> (tempfile::TempDir, JsonProfileRepository) {
        let dir = tempfile::tempdir().unwrap();
        let repo = JsonProfileRepository::new(dir.path());
        (dir, repo)
    }

    #[test]
    fn roundtrip_load_save_load() {
        let (_dir, repo) = setup_tmp_dir();

        let schemas = vec![
            CommandSchema::new(
                "fire",
                vec!["огонь".into(), "стрелять".into()],
                CommandAction::key_press("f"),
                10,
                "Fire command",
            )
            .unwrap(),
            CommandSchema::new(
                "brake",
                vec!["тормоз".into()],
                CommandAction::key_hold("b", 200).unwrap(),
                5,
                "Brake",
            )
            .unwrap(),
        ];

        repo.save_profile("test_profile", &schemas).unwrap();

        let loaded = repo.load_profile("test_profile").unwrap();
        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded[0].id, "fire");
        assert_eq!(loaded[0].phrase_variations, vec!["огонь", "стрелять"]);
        assert_eq!(loaded[0].priority, 10);
        assert_eq!(loaded[0].action, CommandAction::key_press("f"));
        assert_eq!(loaded[1].id, "brake");
        assert_eq!(loaded[1].action, CommandAction::key_hold("b", 200).unwrap());

        repo.save_profile("test_profile_2", &loaded).unwrap();
        let reloaded = repo.load_profile("test_profile_2").unwrap();
        assert_eq!(loaded, reloaded);
    }

    #[test]
    fn list_profiles_empty_dir() {
        let (_dir, repo) = setup_tmp_dir();
        let names = repo.list_profiles().unwrap();
        assert!(names.is_empty());
    }

    #[test]
    fn list_profiles_returns_sorted_json_files() {
        let (_dir, repo) = setup_tmp_dir();

        repo.save_profile("beta", &[]).unwrap();
        repo.save_profile("alpha", &[]).unwrap();

        let names = repo.list_profiles().unwrap();
        assert_eq!(names, vec!["alpha", "beta"]);
    }

    #[test]
    fn load_nonexistent_returns_error() {
        let (_dir, repo) = setup_tmp_dir();
        let result = repo.load_profile("no_such_profile");
        assert!(result.is_err());
        let msg = result.unwrap_err().to_string();
        assert!(msg.contains("failed to read"), "unexpected error: {msg}");
    }

    #[test]
    fn save_creates_directory_if_missing() {
        let dir = tempfile::tempdir().unwrap();
        let nested = dir.path().join("sub").join("dir");
        let repo = JsonProfileRepository::new(&nested);

        repo.save_profile("test", &[]).unwrap();
        assert!(nested.join("test.ru.json").exists());
    }

    #[test]
    fn exact_file_name_wins_over_localized_variants() {
        let (dir, repo) = setup_tmp_dir();
        std::fs::write(
            dir.path().join("custom.json"),
            r#"{"title":"exact","commands":[]}"#,
        )
        .unwrap();
        std::fs::write(
            dir.path().join("custom.ru.json"),
            r#"{"title":"ru","commands":[]}"#,
        )
        .unwrap();

        let def = repo.load_profile_definition("custom").unwrap();
        assert_eq!(def.title.as_deref(), Some("exact"));
    }

    #[test]
    fn current_language_variant_is_selected() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("game.ru.json"),
            r#"{"title":"ru","commands":[]}"#,
        )
        .unwrap();
        std::fs::write(
            dir.path().join("game.en.json"),
            r#"{"title":"en","commands":[]}"#,
        )
        .unwrap();

        let lang = LanguageHandle::new(Language::En);
        let repo = JsonProfileRepository::with_language(dir.path(), lang.clone());
        assert_eq!(
            repo.load_profile_definition("game")
                .unwrap()
                .title
                .as_deref(),
            Some("en")
        );

        lang.set(Language::Ru);
        assert_eq!(
            repo.load_profile_definition("game")
                .unwrap()
                .title
                .as_deref(),
            Some("ru")
        );
    }

    #[test]
    fn falls_back_to_other_language_when_current_missing() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("game.ru.json"),
            r#"{"title":"ru only","commands":[]}"#,
        )
        .unwrap();

        let repo =
            JsonProfileRepository::with_language(dir.path(), LanguageHandle::new(Language::En));
        assert_eq!(
            repo.load_profile_definition("game")
                .unwrap()
                .title
                .as_deref(),
            Some("ru only")
        );
    }

    #[test]
    fn list_profiles_dedupes_language_variants() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["game.ru.json", "game.en.json", "user_custom.json"] {
            std::fs::write(dir.path().join(name), r#"{"commands":[]}"#).unwrap();
        }
        let repo = JsonProfileRepository::new(dir.path());
        assert_eq!(repo.list_profiles().unwrap(), vec!["game", "user_custom"]);
    }

    #[test]
    fn save_overwrites_legacy_file_in_place() {
        let (dir, repo) = setup_tmp_dir();
        std::fs::write(dir.path().join("legacy.json"), r#"{"commands":[]}"#).unwrap();

        repo.save_profile("legacy", &[]).unwrap();
        assert!(dir.path().join("legacy.json").exists());
        assert!(!dir.path().join("legacy.ru.json").exists());
    }

    #[test]
    fn profile_summaries_expose_titles() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("game.ru.json"),
            r#"{"title":"Игра","commands":[]}"#,
        )
        .unwrap();
        let repo = JsonProfileRepository::new(dir.path());
        let summaries = repo.profile_summaries().unwrap();
        assert_eq!(summaries.len(), 1);
        assert_eq!(summaries[0].id, "game");
        assert_eq!(summaries[0].title.as_deref(), Some("Игра"));
    }

    fn tracked_profiles_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(|p| p.parent())
            .unwrap()
            .join("profiles")
    }

    #[test]
    fn compatibility_mw5mercs_default() {
        let repo = JsonProfileRepository::new(tracked_profiles_dir());
        let schemas = repo.load_profile("mw5mercs.default").unwrap();
        assert!(!schemas.is_empty(), "profile should have leaf commands");

        let cancel = schemas.iter().find(|s| s.id == "cancel_order");
        assert!(cancel.is_some(), "cancel_order should exist");
        let cancel = cancel.unwrap();
        assert_eq!(cancel.action, CommandAction::key_press("f5"));
        assert!(cancel.phrase_variations.contains(&"отмена".to_string()));
    }

    #[test]
    fn compatibility_mw5clans_default() {
        let repo = JsonProfileRepository::new(tracked_profiles_dir());
        let schemas = repo.load_profile("mw5clans.default").unwrap();
        assert!(!schemas.is_empty());

        let night_vision = schemas.iter().find(|s| s.id == "night_vision");
        assert!(night_vision.is_some());
        let nv = night_vision.unwrap();
        assert_eq!(nv.action, CommandAction::key_press("n"));

        let overheat = schemas.iter().find(|s| s.id == "overheat");
        assert!(overheat.is_some());
        assert_eq!(overheat.unwrap().action, CommandAction::key_press("o"));
    }

    #[test]
    fn compatibility_mw5clans_wot() {
        let repo = JsonProfileRepository::new(tracked_profiles_dir());
        let schemas = repo.load_profile("mw5clans_wot.default").unwrap();
        assert!(!schemas.is_empty());
    }

    #[test]
    fn extract_only_leaf_commands_from_nested() {
        let json = r#"{
            "title": "test",
            "commands": [
                {
                    "name": "order",
                    "type": "sequence",
                    "commands": [
                        {
                            "name": "subject",
                            "type": "oneOf",
                            "commands": [
                                {
                                    "name": "to_all",
                                    "phrase_variations": ["все", "отряд"],
                                    "priority": 1,
                                    "action": { "type": "key_press", "key": "f1" }
                                },
                                {
                                    "name": "to_first",
                                    "phrase_variations": ["первый"],
                                    "priority": 1,
                                    "action": { "type": "key_press", "key": "f2" }
                                }
                            ]
                        }
                    ]
                },
                {
                    "name": "fire",
                    "phrase_variations": ["огонь"],
                    "priority": 5,
                    "action": { "type": "key_press", "key": "f" }
                }
            ]
        }"#;

        let profile: ProfileFile = serde_json::from_str(json).unwrap();
        let schemas = JsonProfileRepository::extract_leaf_commands(&profile.commands);

        assert_eq!(schemas.len(), 3);
        let names: Vec<&str> = schemas.iter().map(|s| s.id.as_str()).collect();
        assert!(names.contains(&"to_all"));
        assert!(names.contains(&"to_first"));
        assert!(names.contains(&"fire"));
    }

    #[test]
    fn subject_directive_extracts_subjects_and_directives() {
        let json = r#"{
            "title": "test",
            "commands": [
                {
                    "name": "order",
                    "type": "subjectDirective",
                    "max_subjects": 2,
                    "subject_noise_words": ["и"],
                    "subjects": [
                        {
                            "name": "alpha",
                            "phrase_variations": ["альфа"],
                            "groups": ["lancemate"],
                            "can_combine": true,
                            "priority": 1,
                            "action": { "type": "key_press", "key": "f2" }
                        }
                    ],
                    "directives": [
                        {
                            "name": "attack",
                            "phrase_variations": ["атакуй"],
                            "allowed_subject_groups": ["lancemate"],
                            "priority": 2,
                            "action": { "type": "key_press", "key": "f1" }
                        }
                    ]
                }
            ]
        }"#;

        let profile: ProfileFile = serde_json::from_str(json).unwrap();
        let schemas = JsonProfileRepository::extract_leaf_commands(&profile.commands);

        let names: Vec<&str> = schemas.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(names, vec!["alpha", "attack"]);
    }

    #[test]
    fn subject_directive_loads_tree_shape() {
        let json = r#"{
            "title": "test",
            "commands": [
                {
                    "name": "order",
                    "type": "subjectDirective",
                    "max_subjects": 2,
                    "subject_noise_words": ["и"],
                    "subjects": [
                        {
                            "name": "alpha",
                            "phrase_variations": ["альфа"],
                            "groups": ["lancemate"],
                            "can_combine": true,
                            "priority": 1,
                            "action": { "type": "key_press", "key": "f2" }
                        }
                    ],
                    "directives": [
                        {
                            "name": "attack",
                            "phrase_variations": ["атакуй"],
                            "allowed_subject_groups": ["lancemate"],
                            "priority": 2,
                            "action": { "type": "key_press", "key": "f1" }
                        }
                    ]
                }
            ]
        }"#;

        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("subject_directive.json"), json).unwrap();
        let repo = JsonProfileRepository::new(dir.path());
        let nodes = repo.load_profile_nodes("subject_directive").unwrap();

        assert_eq!(nodes.len(), 1);
        assert!(matches!(&nodes[0], CommandNode::SubjectDirective { .. }));
    }

    #[test]
    fn loads_display_metadata_profile_title_and_inherited_category() {
        let json = r#"{
            "title": "Display Profile",
            "commands": [
                {
                    "name": "order",
                    "title": "Приказы",
                    "description": "Отдать приказ.",
                    "category": "Команды отряду",
                    "mod": "Fleet",
                    "type": "subjectDirective",
                    "max_subjects": 1,
                    "subjects": [
                        {
                            "name": "alpha",
                            "title": "Альфа",
                            "phrase_variations": ["альфа"],
                            "groups": ["lancemate"],
                            "action": { "type": "key_press", "key": "f2" }
                        }
                    ],
                    "directives": [
                        {
                            "name": "attack",
                            "title": "Атаковать",
                            "description": "Атаковать текущую цель.",
                            "mod": "Combat",
                            "phrase_variations": ["атакуй"],
                            "allowed_subject_groups": ["lancemate"],
                            "action": { "type": "key_press", "key": "f1" }
                        }
                    ]
                }
            ]
        }"#;

        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("display.json"), json).unwrap();
        let repo = JsonProfileRepository::new(dir.path());
        let definition = repo.load_profile_definition("display").unwrap();

        assert_eq!(definition.title.as_deref(), Some("Display Profile"));
        let CommandNode::SubjectDirective {
            display,
            subjects,
            directives,
            ..
        } = &definition.commands[0]
        else {
            panic!("subject directive expected");
        };
        assert_eq!(subjects[0].display.mod_name.as_deref(), Some("Fleet"));
        assert_eq!(directives[0].display.mod_name.as_deref(), Some("Combat"));
        assert_eq!(display.title.as_deref(), Some("Приказы"));
        assert_eq!(display.category.as_deref(), Some("Команды отряду"));
        assert_eq!(subjects[0].display.title.as_deref(), Some("Альфа"));
        assert_eq!(
            subjects[0].display.category.as_deref(),
            Some("Команды отряду")
        );
        assert_eq!(
            directives[0].display.description.as_deref(),
            Some("Атаковать текущую цель.")
        );
        assert_eq!(
            directives[0].display.category.as_deref(),
            Some("Команды отряду")
        );
    }

    #[test]
    fn legacy_profile_without_display_metadata_stays_valid() {
        let json = r#"{
            "commands": [{
                "name": "legacy_command",
                "phrase_variations": ["старая команда"],
                "action": { "type": "key_press", "key": "k" }
            }]
        }"#;

        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("legacy.json"), json).unwrap();
        let repo = JsonProfileRepository::new(dir.path());
        let definition = repo.load_profile_definition("legacy").unwrap();

        assert_eq!(definition.title, None);
        assert_eq!(
            definition.commands[0].display(),
            &CommandDisplayMetadata::default()
        );
    }

    #[test]
    fn subject_directive_allows_subject_without_action() {
        let json = r#"{
            "title": "test",
            "commands": [
                {
                    "name": "order",
                    "type": "subjectDirective",
                    "max_subjects": 1,
                    "subjects": [
                        {
                            "name": "reinforcement",
                            "phrase_variations": ["подкрепление"],
                            "groups": ["reinforcement"]
                        }
                    ],
                    "directives": [
                        {
                            "name": "attack",
                            "phrase_variations": ["атакуй"],
                            "allowed_subject_groups": ["reinforcement"],
                            "priority": 2,
                            "action": { "type": "key_press", "key": "numpad7" }
                        }
                    ]
                }
            ]
        }"#;

        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("subject_no_action.json"), json).unwrap();
        let repo = JsonProfileRepository::new(dir.path());

        let nodes = repo.load_profile_nodes("subject_no_action").unwrap();
        assert_eq!(nodes.len(), 1);
        assert!(matches!(&nodes[0], CommandNode::SubjectDirective { .. }));

        let schemas = repo.load_profile("subject_no_action").unwrap();
        let ids: Vec<&str> = schemas.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, vec!["attack"]);
    }

    #[test]
    fn subject_directive_rejects_missing_group_metadata() {
        let cases = [
            r#"{
                "title": "test",
                "commands": [
                    {
                        "name": "order",
                        "type": "subjectDirective",
                        "max_subjects": 2,
                        "subjects": [],
                        "directives": [
                            {
                                "name": "attack",
                                "phrase_variations": ["атакуй"],
                                "allowed_subject_groups": ["lancemate"],
                                "action": { "type": "key_press", "key": "f1" }
                            }
                        ]
                    }
                ]
            }"#,
            r#"{
                "title": "test",
                "commands": [
                    {
                        "name": "order",
                        "type": "subjectDirective",
                        "max_subjects": 2,
                        "subjects": [
                            {
                                "name": "alpha",
                                "phrase_variations": ["альфа"],
                                "groups": [],
                                "action": { "type": "key_press", "key": "f2" }
                            }
                        ],
                        "directives": [
                            {
                                "name": "attack",
                                "phrase_variations": ["атакуй"],
                                "allowed_subject_groups": ["lancemate"],
                                "action": { "type": "key_press", "key": "f1" }
                            }
                        ]
                    }
                ]
            }"#,
            r#"{
                "title": "test",
                "commands": [
                    {
                        "name": "order",
                        "type": "subjectDirective",
                        "max_subjects": 2,
                        "subjects": [
                            {
                                "name": "alpha",
                                "phrase_variations": ["альфа"],
                                "groups": ["lancemate"],
                                "action": { "type": "key_press", "key": "f2" }
                            }
                        ],
                        "directives": [
                            {
                                "name": "attack",
                                "phrase_variations": ["атакуй"],
                                "allowed_subject_groups": [],
                                "action": { "type": "key_press", "key": "f1" }
                            }
                        ]
                    }
                ]
            }"#,
            r#"{
                "title": "test",
                "commands": [
                    {
                        "name": "order",
                        "type": "subjectDirective",
                        "max_subjects": 2,
                        "subjects": [
                            {
                                "name": "alpha",
                                "phrase_variations": ["альфа"],
                                "groups": ["lancemate"],
                                "action": { "type": "key_press", "key": "f2" }
                            }
                        ],
                        "directives": []
                    }
                ]
            }"#,
        ];

        for (idx, json) in cases.iter().enumerate() {
            let dir = tempfile::tempdir().unwrap();
            std::fs::write(dir.path().join("invalid.json"), json).unwrap();
            let repo = JsonProfileRepository::new(dir.path());
            assert!(
                repo.load_profile_nodes("invalid").is_err(),
                "case {idx} should fail"
            );
        }
    }

    #[test]
    fn load_profile_nodes_keeps_tree_shape() {
        let json = r#"{
            "title": "test",
            "commands": [
                {
                    "name": "order",
                    "type": "sequence",
                    "commands": [
                        {
                            "name": "subject",
                            "type": "oneOf",
                            "commands": [
                                {
                                    "name": "to_all",
                                    "phrase_variations": ["все", "отряд"],
                                    "priority": 1,
                                    "action": { "type": "key_press", "key": "f1" }
                                },
                                {
                                    "name": "to_first",
                                    "phrase_variations": ["первый"],
                                    "priority": 1,
                                    "action": { "type": "key_press", "key": "f2" }
                                }
                            ]
                        }
                    ]
                },
                {
                    "name": "fire",
                    "phrase_variations": ["огонь"],
                    "priority": 5,
                    "action": { "type": "key_press", "key": "f" }
                }
            ]
        }"#;

        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("nested.json"), json).unwrap();
        let repo = JsonProfileRepository::new(dir.path());
        let nodes = repo.load_profile_nodes("nested").unwrap();
        assert_eq!(nodes.len(), 2);
        assert!(matches!(&nodes[0], CommandNode::Sequence { .. }));
        assert!(matches!(&nodes[1], CommandNode::Leaf { .. }));
    }

    #[test]
    fn rejects_duplicate_ids_in_subject_directives() {
        let json = r#"{
            "title": "dup",
            "commands": [
                {
                    "name": "order",
                    "type": "subjectDirective",
                    "max_subjects": 1,
                    "subjects": [
                        {
                            "name": "tank",
                            "phrase_variations": ["танки"],
                            "groups": ["tank"]
                        }
                    ],
                    "directives": [
                        {
                            "name": "follow_me",
                            "phrase_variations": ["за мной"],
                            "allowed_subject_groups": ["tank"],
                            "action": { "type": "key_press", "key": "numpad6" }
                        }
                    ]
                },
                {
                    "name": "other_order",
                    "type": "subjectDirective",
                    "max_subjects": 1,
                    "subjects": [
                        {
                            "name": "lance",
                            "phrase_variations": ["браво"],
                            "groups": ["lancemate"]
                        }
                    ],
                    "directives": [
                        {
                            "name": "follow_me",
                            "phrase_variations": ["ко мне"],
                            "allowed_subject_groups": ["lancemate"],
                            "action": { "type": "key_press", "key": "f2" }
                        }
                    ]
                }
            ]
        }"#;

        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("dup.json"), json).unwrap();
        let repo = JsonProfileRepository::new(dir.path());

        let err = repo.load_profile("dup").unwrap_err().to_string();
        assert!(err.contains("duplicate command id 'follow_me'"));
    }
}
