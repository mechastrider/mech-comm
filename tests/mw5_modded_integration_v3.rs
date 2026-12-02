//! Integration coverage for MW5 Mercenaries commands provided by game mods.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};

use mech_comm_application::dto::{AppConfig, Language, LanguageHandle};
use mech_comm_application::ports::{CommandAnalyzer, GatedCommandAnalyzer, ProfileRepository};
use mech_comm_domain::{CompoundRecognizedCommand, RecognizedCommand};
use mech_comm_infrastructure::command::{
    merge_nodes_with_system, JsonProfileRepository, PhoneticCommandAnalyzerV3,
};

const DEFAULT_PROFILE_ID: &str = "mw5mercs.default";
const MODDED_PROFILE_ID: &str = "mw5mercs_modded.default";

#[derive(Debug, Clone, PartialEq, Eq)]
struct ExpectedCommand {
    root: String,
    leaves: Vec<String>,
}

impl ExpectedCommand {
    fn simple(root: impl Into<String>) -> Self {
        Self {
            root: root.into(),
            leaves: Vec::new(),
        }
    }

    fn compound(root: impl Into<String>, leaves: &[&str]) -> Self {
        Self {
            root: root.into(),
            leaves: leaves.iter().map(|leaf| (*leaf).to_string()).collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum AnalyzedCommand {
    Flat(RecognizedCommand),
    Compound(CompoundRecognizedCommand),
}

fn profiles_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("profiles")
}

fn modded_analyzer_v3() -> Arc<dyn CommandAnalyzer> {
    let repo = JsonProfileRepository::new(profiles_dir());
    let profile_nodes = repo
        .load_profile_nodes(MODDED_PROFILE_ID)
        .expect("load modded MW5 profile nodes");
    let all_nodes = merge_nodes_with_system(profile_nodes, Language::Ru);
    let config = AppConfig::default().command_analyzer;
    let raw: Arc<dyn CommandAnalyzer> = Arc::new(PhoneticCommandAnalyzerV3::new(
        Arc::new(RwLock::new(all_nodes)),
        LanguageHandle::new(Language::Ru),
        config.max_ngram_length,
        config.min_confidence,
        config.v3.early_gate_max_words,
        config.v3.top_n,
        config.v3.short_word_max_len,
    ));

    Arc::new(GatedCommandAnalyzer::new(raw, config.execution_gate))
}

fn analyze_text(analyzer: &dyn CommandAnalyzer, text: &str) -> Vec<AnalyzedCommand> {
    let words: Vec<String> = text.split_whitespace().map(String::from).collect();
    if words.is_empty() {
        return Vec::new();
    }

    let compounds = analyzer.analyze_compound(&words);
    if !compounds.is_empty() {
        return compounds
            .into_iter()
            .map(|command| {
                if command.matched_leaves.len() == 1
                    && command.root_id == command.matched_leaves[0].schema_id
                {
                    AnalyzedCommand::Flat(command.matched_leaves[0].clone())
                } else {
                    AnalyzedCommand::Compound(command)
                }
            })
            .collect();
    }

    analyzer
        .analyze(&words)
        .into_iter()
        .map(AnalyzedCommand::Flat)
        .collect()
}

fn to_expected(commands: &[AnalyzedCommand]) -> Vec<ExpectedCommand> {
    commands
        .iter()
        .map(|command| match command {
            AnalyzedCommand::Flat(recognized) => {
                ExpectedCommand::simple(recognized.schema_id.clone())
            }
            AnalyzedCommand::Compound(compound) => ExpectedCommand::compound(
                compound.root_id.clone(),
                &compound
                    .matched_leaves
                    .iter()
                    .map(|leaf| leaf.schema_id.as_str())
                    .collect::<Vec<_>>(),
            ),
        })
        .collect()
}

#[test]
fn modded_commands_are_only_in_modded_profile() {
    let repo = JsonProfileRepository::new(profiles_dir());
    let default_ids: HashSet<String> = repo
        .load_profile(DEFAULT_PROFILE_ID)
        .expect("load default MW5 profile")
        .into_iter()
        .map(|schema| schema.id)
        .collect();
    let modded_ids: HashSet<String> = repo
        .load_profile(MODDED_PROFILE_ID)
        .expect("load modded MW5 profile")
        .into_iter()
        .map(|schema| schema.id)
        .collect();
    let modded_command_ids = [
        "call_fighter",
        "recall_aircraft",
        "request_reinforcements",
        "reinforcement_go_to_position",
        "reinforcement_attack_target",
        "tank_follow_me",
        "tank_go_to_position",
        "tank_attack_target",
    ];

    for command_id in modded_command_ids {
        assert!(
            !default_ids.contains(command_id),
            "{command_id} must not be present in the default profile"
        );
        assert!(
            modded_ids.contains(command_id),
            "{command_id} must be present in the modded profile"
        );
    }
}

#[test]
fn analyze_modded_commands_through_execution_gate() {
    let analyzer = modded_analyzer_v3();
    let cases: &[(&str, Vec<ExpectedCommand>)] = &[
        (
            "вызываю истребитель",
            vec![ExpectedCommand::simple("call_fighter")],
        ),
        (
            "запрашиваю истребитель",
            vec![ExpectedCommand::simple("call_fighter")],
        ),
        ("есть мы захватили истребитель", vec![]),
        ("захватили истребитель", vec![]),
        ("истребитель", vec![]),
        (
            "истребитель возвращайся на базу",
            vec![ExpectedCommand::simple("recall_aircraft")],
        ),
        (
            "запрашиваю подкрепление",
            vec![ExpectedCommand::simple("request_reinforcements")],
        ),
        (
            "подкрепление на позицию",
            vec![ExpectedCommand::simple("reinforcement_go_to_position")],
        ),
        (
            "второй отряд атаковать",
            vec![ExpectedCommand::simple("reinforcement_attack_target")],
        ),
        (
            "второй ленс уничтожить цель",
            vec![ExpectedCommand::simple("reinforcement_attack_target")],
        ),
        (
            "танки следуй за мной",
            vec![ExpectedCommand::simple("tank_follow_me")],
        ),
        (
            "танки на позицию",
            vec![ExpectedCommand::simple("tank_go_to_position")],
        ),
        (
            "танки атаковать",
            vec![ExpectedCommand::simple("tank_attack_target")],
        ),
        ("подкрепление", vec![]),
        ("танки", vec![]),
        ("лучше взять танки мне кажется", vec![]),
    ];

    for (input, expected) in cases {
        let actual = to_expected(&analyze_text(analyzer.as_ref(), input));
        assert_eq!(actual, *expected, "input: {input}");
    }
}
