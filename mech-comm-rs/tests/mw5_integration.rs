//! Integration tests mirroring `prototype/tests/integration/test_phonetic_command_analyzer_mw5_integration.py`:
//! MW5 Mercenaries preset, compound `order` command, flat top-level commands, phonetic approximations,
//! incomplete phrases and false positives.
//!
//! Built-in system commands are prepended in the desktop preset load; this harness uses raw JSON from the repo only.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::Instant;

use mech_comm_application::ports::{CommandAnalyzer, PresetRepository};
use mech_comm_domain::{CommandNode, CompoundRecognizedCommand, RecognizedCommand};
use mech_comm_infrastructure::command::{
    JsonPresetRepository, PhoneticCommandAnalyzer, RussianPhoneticEncoder,
};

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
            leaves: leaves.iter().map(|s| (*s).to_string()).collect(),
        }
    }
}

fn presets_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("presets")
}

fn mw5_analyzer() -> PhoneticCommandAnalyzer {
    let repo = JsonPresetRepository::new(presets_dir());
    let command_nodes = repo
        .load_preset_nodes("mw5mercs.default")
        .expect("load mw5mercs.default preset nodes");

    // Same thresholds as `prototype/config/app_config.yaml` (Python integration test fixture).
    PhoneticCommandAnalyzer::new(
        Arc::new(RwLock::new(vec![])),
        Arc::new(RwLock::new(command_nodes)),
        Box::new(RussianPhoneticEncoder),
        0.70,
    )
    .with_phoneme_thresholds(vec![0.90, 0.75, 0.60])
    .with_levenshtein_thresholds(vec![0.80, 0.70, 0.60])
}

/// Same semantics as Python `PhoneticCommandAnalyzer.analyze_text`: if any compound matches exist,
/// return only those; otherwise flat n-gram matching on top-level leaf schemas extracted from the tree.
fn analyze_text(analyzer: &PhoneticCommandAnalyzer, text: &str) -> Vec<AnalyzedCommand> {
    let text = text.trim();
    if text.is_empty() {
        return Vec::new();
    }
    let words: Vec<String> = text.split_whitespace().map(String::from).collect();
    if words.is_empty() {
        return Vec::new();
    }

    let compounds = analyzer.analyze_compound(&words);
    if !compounds.is_empty() {
        // Python `_match_compound_commands`: top-level `LeafCommand` matches become
        // `RecognizedCommand`, not `CompoundRecognizedCommand` (see prototype phonetic_command_analyzer.py).
        // Rust always builds `CompoundRecognizedCommand`; unwrap the leaf-only case.
        return compounds
            .into_iter()
            .map(|c| {
                if c.matched_leaves.len() == 1 && c.root_id == c.matched_leaves[0].schema_id {
                    AnalyzedCommand::Flat(c.matched_leaves[0].clone())
                } else {
                    AnalyzedCommand::Compound(c)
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

#[derive(Debug, Clone, PartialEq)]
enum AnalyzedCommand {
    Flat(RecognizedCommand),
    Compound(CompoundRecognizedCommand),
}

fn to_expected(commands: &[AnalyzedCommand]) -> Vec<ExpectedCommand> {
    commands
        .iter()
        .map(|c| match c {
            AnalyzedCommand::Flat(r) => ExpectedCommand::simple(r.schema_id.clone()),
            AnalyzedCommand::Compound(co) => ExpectedCommand::compound(
                co.root_id.clone(),
                &co.matched_leaves
                    .iter()
                    .map(|l| l.schema_id.as_str())
                    .collect::<Vec<_>>(),
            ),
        })
        .collect()
}

fn collect_node_ids(node: &CommandNode, out: &mut HashSet<String>) {
    out.insert(node.id().to_string());
    match node {
        CommandNode::Leaf { .. } => {}
        CommandNode::Sequence { children, .. } | CommandNode::OneOf { children, .. } => {
            for ch in children {
                collect_node_ids(ch, out);
            }
        }
    }
}

fn all_node_ids(roots: &[CommandNode]) -> HashSet<String> {
    let mut s = HashSet::new();
    for n in roots {
        collect_node_ids(n, &mut s);
    }
    s
}

#[test]
fn command_nodes_loaded_from_preset() {
    let repo = JsonPresetRepository::new(presets_dir());
    let nodes = repo
        .load_preset_nodes("mw5mercs.default")
        .expect("load preset nodes");
    let names = all_node_ids(&nodes);

    assert!(names.contains("order"));
    assert!(names.contains("to_all_lance"));
    assert!(names.contains("attack"));
    assert!(names.contains("follow_me"));
    assert!(names.contains("cease_fire"));
    assert!(names.contains("overheat"));
    assert!(names.contains("night_vision"));
    assert!(names.contains("thermovision"));
    assert!(names.contains("light"));
    assert!(names.contains("cancel_order"));
}

/// `(input text, expected commands: (root, leaf ids…); empty leaf list => simple command)`.
#[allow(clippy::type_complexity)]
fn mw5_cases() -> Vec<(&'static str, Vec<(&'static str, Vec<&'static str>)>)> {
    vec![
        // Simple (top-level)
        (
            "переключить тепловую перегрузку",
            vec![("overheat", vec![])],
        ),
        ("переключить ночное видение", vec![("night_vision", vec![])]),
        ("переключить тепловизор", vec![("thermovision", vec![])]),
        ("переключить фонари", vec![("light", vec![])]),
        ("отмена", vec![("cancel_order", vec![])]),
        ("отмена команды", vec![("cancel_order", vec![])]),
        // Compound order: to_all_lance + attack
        (
            "весь отряд атакуй",
            vec![("order", vec!["to_all_lance", "attack"])],
        ),
        (
            "весь ленс атакуй",
            vec![("order", vec!["to_all_lance", "attack"])],
        ),
        (
            "весь ланс атакуй цель",
            vec![("order", vec!["to_all_lance", "attack"])],
        ),
        (
            "приказ копью атакуй цель",
            vec![("order", vec!["to_all_lance", "attack"])],
        ),
        (
            "приказ отряду открыть огонь",
            vec![("order", vec!["to_all_lance", "attack"])],
        ),
        (
            "команда всем открыть огонь",
            vec![("order", vec!["to_all_lance", "attack"])],
        ),
        (
            "команда всему копью займись целью",
            vec![("order", vec!["to_all_lance", "attack"])],
        ),
        (
            "команда ленсу атакуй мою цель",
            vec![("order", vec!["to_all_lance", "attack"])],
        ),
        (
            "всем бойцам займись противником",
            vec![("order", vec!["to_all_lance", "attack"])],
        ),
        (
            "отряд огонь по противнику",
            vec![("order", vec!["to_all_lance", "attack"])],
        ),
        (
            "копье стреляй в него",
            vec![("order", vec!["to_all_lance", "attack"])],
        ),
        // to_all_lance + follow_me
        (
            "весь отряд следуй за мной",
            vec![("order", vec!["to_all_lance", "follow_me"])],
        ),
        (
            "команда всему отряду за мной",
            vec![("order", vec!["to_all_lance", "follow_me"])],
        ),
        (
            "приказ ленсу ко мне",
            vec![("order", vec!["to_all_lance", "follow_me"])],
        ),
        (
            "ленс следовать за мной",
            vec![("order", vec!["to_all_lance", "follow_me"])],
        ),
        // to_all_lance + go_there
        (
            "весь отряд иди на позицию",
            vec![("order", vec!["to_all_lance", "go_there"])],
        ),
        (
            "команда копью удерживай позицию",
            vec![("order", vec!["to_all_lance", "go_there"])],
        ),
        (
            "всему отряду занять позицию",
            vec![("order", vec!["to_all_lance", "go_there"])],
        ),
        (
            "отряд иди в точку",
            vec![("order", vec!["to_all_lance", "go_there"])],
        ),
        (
            "весь ленс займи позицию",
            vec![("order", vec!["to_all_lance", "go_there"])],
        ),
        // to_all_lance + cease_fire
        (
            "весь отряд прекратить огонь",
            vec![("order", vec!["to_all_lance", "cease_fire"])],
        ),
        (
            "команда всем переключить режим огня",
            vec![("order", vec!["to_all_lance", "cease_fire"])],
        ),
        (
            "приказ отряду прекратить огонь",
            vec![("order", vec!["to_all_lance", "cease_fire"])],
        ),
        // to_first_lancemate + directive
        (
            "первый следуй за мной",
            vec![("order", vec!["to_first_lancemate", "follow_me"])],
        ),
        (
            "боец один ко мне",
            vec![("order", vec!["to_first_lancemate", "follow_me"])],
        ),
        (
            "альфа за мной",
            vec![("order", vec!["to_first_lancemate", "follow_me"])],
        ),
        (
            "первый следовать за мной",
            vec![("order", vec!["to_first_lancemate", "follow_me"])],
        ),
        (
            "первый атакуй цель",
            vec![("order", vec!["to_first_lancemate", "attack"])],
        ),
        (
            "альфа займись целью",
            vec![("order", vec!["to_first_lancemate", "attack"])],
        ),
        (
            "боец один иди на точку",
            vec![("order", vec!["to_first_lancemate", "go_there"])],
        ),
        (
            "первый удерживать позицию",
            vec![("order", vec!["to_first_lancemate", "go_there"])],
        ),
        // to_second_lancemate + directive
        (
            "второй займись целью",
            vec![("order", vec!["to_second_lancemate", "attack"])],
        ),
        (
            "боец два стреляй в него",
            vec![("order", vec!["to_second_lancemate", "attack"])],
        ),
        (
            "браво ко мне",
            vec![("order", vec!["to_second_lancemate", "follow_me"])],
        ),
        (
            "второй следуй за мной",
            vec![("order", vec!["to_second_lancemate", "follow_me"])],
        ),
        (
            "второй займи позицию",
            vec![("order", vec!["to_second_lancemate", "go_there"])],
        ),
        (
            "браво иди на позицию",
            vec![("order", vec!["to_second_lancemate", "go_there"])],
        ),
        (
            "боец два прекратить огонь",
            vec![("order", vec!["to_second_lancemate", "cease_fire"])],
        ),
        // to_third_lancemate + directive
        (
            "третий иди на позицию",
            vec![("order", vec!["to_third_lancemate", "go_there"])],
        ),
        (
            "боец три атакуй цель",
            vec![("order", vec!["to_third_lancemate", "attack"])],
        ),
        (
            "чарли следуй за мной",
            vec![("order", vec!["to_third_lancemate", "follow_me"])],
        ),
        (
            "третий ко мне",
            vec![("order", vec!["to_third_lancemate", "follow_me"])],
        ),
        (
            "третий занять позицию",
            vec![("order", vec!["to_third_lancemate", "go_there"])],
        ),
        (
            "чарли переключить режим огня",
            vec![("order", vec!["to_third_lancemate", "cease_fire"])],
        ),
        // Phonetic approximations in compound
        (
            "весь отряд а такую",
            vec![("order", vec!["to_all_lance", "attack"])],
        ),
        (
            "первой следуй за мной",
            vec![("order", vec!["to_first_lancemate", "follow_me"])],
        ),
        (
            "команда всему копье такой тебя цель",
            vec![("order", vec!["to_all_lance", "attack"])],
        ),
        // Incomplete — should not match
        ("весь отряд", vec![]),
        ("первый", vec![]),
        ("атакуй", vec![]),
        // False positives
        ("тебя скопировать то", vec![]),
        ("так как у", vec![]),
        ("краше", vec![]),
        ("как дела погода отличная", vec![]),
    ]
}

fn row_to_expected(row: &[(&str, Vec<&str>)]) -> Vec<ExpectedCommand> {
    row.iter()
        .map(|(root, leaves)| {
            if leaves.is_empty() {
                ExpectedCommand::simple(*root)
            } else {
                ExpectedCommand::compound(*root, leaves)
            }
        })
        .collect()
}

#[test]
fn mw5_parametrized_analyze_text_matches_python_cases() {
    let analyzer = mw5_analyzer();

    for (text, expected_row) in mw5_cases() {
        let result = analyze_text(&analyzer, text);
        let actual = to_expected(&result);
        let expected = row_to_expected(&expected_row);

        if expected.is_empty() {
            assert!(
                result.is_empty(),
                "expected no commands for {text:?}, got {actual:?}"
            );
        } else {
            assert!(
                !result.is_empty(),
                "expected at least one command for {text:?}"
            );
            assert_eq!(
                actual, expected,
                "for {text:?}: expected {expected:?}, got {actual:?}"
            );
        }
    }
}

#[test]
fn phonetic_correction_a_takuyu() {
    let analyzer = mw5_analyzer();
    let result = analyze_text(&analyzer, "весь отряд а такую");
    let actual = to_expected(&result);
    assert_eq!(
        actual,
        vec![ExpectedCommand::compound(
            "order",
            &["to_all_lance", "attack"]
        )]
    );
}

#[test]
fn no_false_positive_unrelated_phrase() {
    let analyzer = mw5_analyzer();
    let result = analyze_text(&analyzer, "привет мир сегодня отличный день");
    assert!(result.is_empty(), "got {:?}", to_expected(&result));
}

#[test]
fn analyze_words_single_token_compat() {
    let analyzer = mw5_analyzer();
    let flat = analyzer.analyze(&["отмена".into()]);
    assert_eq!(flat.len(), 1);
    assert_eq!(flat[0].schema_id, "cancel_order");
}

#[test]
fn analyzer_is_fast_on_sample_phrases() {
    let analyzer = mw5_analyzer();
    let phrases = [
        "весь отряд атакуй",
        "первый следуй за мной",
        "отмена команды",
        "переключить тепловизор",
        "весь ленс прекратить огонь",
    ];
    let start = Instant::now();
    for phrase in phrases {
        let _ = analyze_text(&analyzer, phrase);
    }
    let elapsed = start.elapsed();
    assert!(
        elapsed.as_secs_f64() < 0.1,
        "analysis took {elapsed:?}, expected < 0.1s"
    );
}
