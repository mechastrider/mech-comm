//! Integration tests for PhoneticCommandAnalyzerV3 with MW5 Mercenaries profile.
//!
//! MW5Clans integration-style coverage for the v3 phonetic analyzer (legacy parity suite).
//! V3 uses greedy variation matching with top-N candidate retrieval.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};

use mech_comm_application::dto::{AppConfig, CommandExecutionGateConfig, Language, LanguageHandle};
use mech_comm_application::ports::{CommandAnalyzer, GatedCommandAnalyzer, ProfileRepository};
use mech_comm_domain::{CommandNode, CompoundRecognizedCommand, RecognizedCommand};
use mech_comm_infrastructure::command::{
    merge_nodes_with_system, JsonProfileRepository, PhoneticCommandAnalyzerV3,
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

fn profiles_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("profiles")
}

fn mw5_analyzer_v3_raw() -> PhoneticCommandAnalyzerV3 {
    analyzer_for_profile("mw5mercs.default")
}

fn analyzer_for_profile(profile: &str) -> PhoneticCommandAnalyzerV3 {
    let repo = JsonProfileRepository::new(profiles_dir());
    let profile_nodes = repo
        .load_profile_nodes(profile)
        .expect("load MW5 profile nodes");

    // Merge system commands like the desktop app does
    let all_nodes = merge_nodes_with_system(profile_nodes, Language::Ru);
    let analyzer_config = AppConfig::default().command_analyzer;

    PhoneticCommandAnalyzerV3::new(
        Arc::new(RwLock::new(all_nodes)),
        LanguageHandle::new(Language::Ru),
        analyzer_config.max_ngram_length,
        analyzer_config.min_confidence,
        analyzer_config.v3.early_gate_max_words,
        analyzer_config.v3.top_n,
        analyzer_config.v3.short_word_max_len,
    )
}

#[test]
fn modded_recall_and_call_have_distinct_schema_ids() {
    let gated = GatedCommandAnalyzer::new(
        Arc::new(analyzer_for_profile("mw5mercs_modded.default")),
        AppConfig::default().command_analyzer.execution_gate,
    );
    for (text, expected) in [
        ("отзываю истребитель", "recall_aircraft"),
        ("отзываю перехватчик", "recall_aircraft"),
        ("вызываю истребитель", "call_fighter"),
        ("вызывай истребитель", "call_fighter"),
    ] {
        let words = text
            .split_whitespace()
            .map(String::from)
            .collect::<Vec<_>>();
        let result = gated.analyze(&words);
        assert_eq!(result.len(), 1, "{text}");
        assert_eq!(result[0].schema_id, expected, "{text}");
    }
}

fn mw5_analyzer_v3() -> Arc<dyn CommandAnalyzer> {
    let raw: Arc<dyn CommandAnalyzer> = Arc::new(mw5_analyzer_v3_raw());
    let gate: CommandExecutionGateConfig = AppConfig::default().command_analyzer.execution_gate;
    Arc::new(GatedCommandAnalyzer::new(raw, gate))
}

/// V3 `analyze` returns flat results for single-leaf matches and unwrapped compound leaves.
/// For compound matching, we use `analyze_compound` which returns structured results.
fn analyze_text(analyzer: &dyn CommandAnalyzer, text: &str) -> Vec<AnalyzedCommand> {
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
        CommandNode::SubjectDirective {
            subjects,
            directives,
            ..
        } => {
            for subject in subjects {
                out.insert(subject.id.clone());
            }
            for directive in directives {
                out.insert(directive.id.clone());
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

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[test]
fn command_nodes_loaded_from_profile() {
    let repo = JsonProfileRepository::new(profiles_dir());
    let nodes = repo
        .load_profile_nodes("mw5mercs.default")
        .expect("load profile nodes");
    let names = all_node_ids(&nodes);

    assert!(names.contains("order"));
    assert!(names.contains("to_all_lance"));
    assert!(names.contains("attack"));
    assert!(names.contains("follow_me"));
    assert!(names.contains("toggle_fire"));
    assert!(names.contains("overheat"));
    assert!(names.contains("night_vision"));
    assert!(names.contains("thermovision"));
    assert!(names.contains("light"));
    assert!(names.contains("cancel_order"));
}

/// Parametrized test cases ported from Python V2 integration test.
#[test]
fn analyze_exact_phrases_from_profile() {
    let analyzer = mw5_analyzer_v3();

    let cases: &[(&str, Vec<ExpectedCommand>)] = &[
        // System commands
        (
            "включить связь",
            vec![ExpectedCommand::simple("unmute comms")],
        ),
        (
            "заглушить связь",
            vec![ExpectedCommand::simple("mute comms")],
        ),
        // Simple commands (top-level)
        (
            "переключить тепловую перегрузку",
            vec![ExpectedCommand::simple("overheat")],
        ),
        (
            "переключить ночное видение",
            vec![ExpectedCommand::simple("night_vision")],
        ),
        (
            "переключить тепловизор",
            vec![ExpectedCommand::simple("thermovision")],
        ),
        ("переключить фонари", vec![ExpectedCommand::simple("light")]),
        ("а у меня получилось", vec![]),
        ("равноценный обмен", vec![]),
        ("это это такой", vec![]),
        ("отмена", vec![ExpectedCommand::simple("cancel_order")]),
        ("отбой", vec![ExpectedCommand::simple("cancel_order")]),
        (
            "отмена команды",
            vec![ExpectedCommand::simple("cancel_order")],
        ),
        // Compound order: to_all_lance + attack
        (
            "весь отряд атакуй",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "весь ленс атакуй",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "весь ланс атакуй цель",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "приказ копью атакуй цель",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "приказ отряду открыть огонь",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "команда всем открыть огонь",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "команда всему копью займись целью",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "команда ленсу атакуй мою цель",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "всем бойцам займись противником",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "отряд огонь по противнику",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "копье стреляй в него",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        // to_all_lance + follow_me
        (
            "весь отряд следуй за мной",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "follow_me"],
            )],
        ),
        (
            "команда всему отряду за мной",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "follow_me"],
            )],
        ),
        (
            "приказ ленсу ко мне",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "follow_me"],
            )],
        ),
        (
            "ленс следовать за мной",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "follow_me"],
            )],
        ),
        (
            "все за мной",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "follow_me"],
            )],
        ),
        (
            "все ко мне",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "follow_me"],
            )],
        ),
        // to_all_lance + go_there
        (
            "весь отряд иди на позицию",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "go_there"],
            )],
        ),
        (
            "всему отряду занять позицию",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "go_there"],
            )],
        ),
        ("все занять позицию", vec![]),
        (
            "отряд иди в точку",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "go_there"],
            )],
        ),
        (
            "весь ленс займи позицию",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "go_there"],
            )],
        ),
        // to_all_lance + toggle_fire
        (
            "весь отряд прекратить огонь",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "toggle_fire"],
            )],
        ),
        (
            "команда всем переключить режим огня",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "toggle_fire"],
            )],
        ),
        (
            "приказ отряду прекратить огонь",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "toggle_fire"],
            )],
        ),
        // to_first_lancemate + directive
        (
            "первый следуй за мной",
            vec![ExpectedCommand::compound(
                "order",
                &["to_first_lancemate", "follow_me"],
            )],
        ),
        (
            "альфа за мной",
            vec![ExpectedCommand::compound(
                "order",
                &["to_first_lancemate", "follow_me"],
            )],
        ),
        (
            "первый следовать за мной",
            vec![ExpectedCommand::compound(
                "order",
                &["to_first_lancemate", "follow_me"],
            )],
        ),
        (
            "первый атакуй цель",
            vec![ExpectedCommand::compound(
                "order",
                &["to_first_lancemate", "attack"],
            )],
        ),
        (
            "альфа займись целью",
            vec![ExpectedCommand::compound(
                "order",
                &["to_first_lancemate", "attack"],
            )],
        ),
        (
            "первый удерживать позицию",
            vec![ExpectedCommand::compound(
                "order",
                &["to_first_lancemate", "go_there"],
            )],
        ),
        // to_second_lancemate + directive
        (
            "второй займись целью",
            vec![ExpectedCommand::compound(
                "order",
                &["to_second_lancemate", "attack"],
            )],
        ),
        (
            "вторую занять позицию",
            vec![ExpectedCommand::compound(
                "order",
                &["to_second_lancemate", "go_there"],
            )],
        ),
        (
            "браво ко мне",
            vec![ExpectedCommand::compound(
                "order",
                &["to_second_lancemate", "follow_me"],
            )],
        ),
        (
            "второй следуй за мной",
            vec![ExpectedCommand::compound(
                "order",
                &["to_second_lancemate", "follow_me"],
            )],
        ),
        (
            "второй займи позицию",
            vec![ExpectedCommand::compound(
                "order",
                &["to_second_lancemate", "go_there"],
            )],
        ),
        (
            "браво иди на позицию",
            vec![ExpectedCommand::compound(
                "order",
                &["to_second_lancemate", "go_there"],
            )],
        ),
        (
            "брала сходи туда",
            vec![ExpectedCommand::compound(
                "order",
                &["to_second_lancemate", "go_there"],
            )],
        ),
        // to_third_lancemate + directive
        (
            "третий иди на позицию",
            vec![ExpectedCommand::compound(
                "order",
                &["to_third_lancemate", "go_there"],
            )],
        ),
        (
            "чарли следуй за мной",
            vec![ExpectedCommand::compound(
                "order",
                &["to_third_lancemate", "follow_me"],
            )],
        ),
        (
            "третий ко мне",
            vec![ExpectedCommand::compound(
                "order",
                &["to_third_lancemate", "follow_me"],
            )],
        ),
        (
            "третий занять позицию",
            vec![ExpectedCommand::compound(
                "order",
                &["to_third_lancemate", "go_there"],
            )],
        ),
        (
            "чарли переключить режим огня",
            vec![ExpectedCommand::compound(
                "order",
                &["to_third_lancemate", "toggle_fire"],
            )],
        ),
        // Multi-subject order fan-out
        (
            "альфа и чарли атакуйте",
            vec![ExpectedCommand::compound(
                "order",
                &[
                    "to_first_lancemate",
                    "attack",
                    "to_third_lancemate",
                    "attack",
                ],
            )],
        ),
        (
            "альфа чарли атакуйте",
            vec![ExpectedCommand::compound(
                "order",
                &[
                    "to_first_lancemate",
                    "attack",
                    "to_third_lancemate",
                    "attack",
                ],
            )],
        ),
        (
            "чарли альфа атакуйте",
            vec![ExpectedCommand::compound(
                "order",
                &[
                    "to_third_lancemate",
                    "attack",
                    "to_first_lancemate",
                    "attack",
                ],
            )],
        ),
        (
            "альфа браво чарли атакуйте цель",
            vec![ExpectedCommand::compound(
                "order",
                &[
                    "to_first_lancemate",
                    "attack",
                    "to_second_lancemate",
                    "attack",
                    "to_third_lancemate",
                    "attack",
                ],
            )],
        ),
        (
            "альфа брауз занять позицию",
            vec![ExpectedCommand::compound(
                "order",
                &[
                    "to_first_lancemate",
                    "go_there",
                    "to_second_lancemate",
                    "go_there",
                ],
            )],
        ),
        (
            "анфа брава атакуй",
            vec![ExpectedCommand::compound(
                "order",
                &[
                    "to_first_lancemate",
                    "attack",
                    "to_second_lancemate",
                    "attack",
                ],
            )],
        ),
        (
            "альша брава атакуй",
            vec![ExpectedCommand::compound(
                "order",
                &[
                    "to_first_lancemate",
                    "attack",
                    "to_second_lancemate",
                    "attack",
                ],
            )],
        ),
        (
            "браватакуй",
            vec![ExpectedCommand::compound(
                "order",
                &["to_second_lancemate", "attack"],
            )],
        ),
        (
            "альфа белла атакуй",
            vec![ExpectedCommand::compound(
                "order",
                &[
                    "to_first_lancemate",
                    "attack",
                    "to_second_lancemate",
                    "attack",
                ],
            )],
        ),
        (
            "бравый чарли атакуйте",
            vec![ExpectedCommand::compound(
                "order",
                &[
                    "to_second_lancemate",
                    "attack",
                    "to_third_lancemate",
                    "attack",
                ],
            )],
        ),
        ("отряд и альфа атакуйте", vec![]),
        (
            "альфа альфа атакуйте",
            vec![ExpectedCommand::compound(
                "order",
                &["to_first_lancemate", "attack"],
            )],
        ),
        // Phonetic approximations in compound
        (
            "весь отряд а такую",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "первой следуй за мной",
            vec![ExpectedCommand::compound(
                "order",
                &["to_first_lancemate", "follow_me"],
            )],
        ),
        (
            "команда всему копье такой тебя цель",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "команда всем атакое тебя цель",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        // Sherpa-derived phrases (from stt fixtures / diagnostics)
        (
            "а то яд за мной",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "follow_me"],
            )],
        ),
        (
            "альфа занять позицию",
            vec![ExpectedCommand::compound(
                "order",
                &["to_first_lancemate", "go_there"],
            )],
        ),
        (
            "браво за мной",
            vec![ExpectedCommand::compound(
                "order",
                &["to_second_lancemate", "follow_me"],
            )],
        ),
        (
            "червём за мной",
            vec![ExpectedCommand::compound(
                "order",
                &["to_third_lancemate", "follow_me"],
            )],
        ),
        (
            "это я занять позицию",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "go_there"],
            )],
        ),
        (
            "чайль открой огонь",
            vec![ExpectedCommand::compound(
                "order",
                &["to_third_lancemate", "attack"],
            )],
        ),
        (
            "переключить ночновидение",
            vec![ExpectedCommand::simple("night_vision")],
        ),
        (
            "а ты это такой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "ответ а такой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "ответ он такой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "кто-то такой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "а ты отка такой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "а ты от такой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "а тогда ты такой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "ответа такой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "отведа такой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "это такой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "а ты отсе за мной",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "follow_me"],
            )],
        ),
        (
            "ответ атакуй",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "что у меня такой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_third_lancemate", "attack"],
            )],
        ),
        (
            "человек я такой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_third_lancemate", "attack"],
            )],
        ),
        ("и от атакуй", vec![]),
        (
            "а даёт за мной",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "follow_me"],
            )],
        ),
        (
            "а то я за мной",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "follow_me"],
            )],
        ),
        (
            "альф позависим",
            vec![ExpectedCommand::compound(
                "order",
                &["to_first_lancemate", "attack"],
            )],
        ),
        // Additional requested phrases
        (
            "а то ряд за мной",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "follow_me"],
            )],
        ),
        (
            "чарль открой огонь",
            vec![ExpectedCommand::compound(
                "order",
                &["to_third_lancemate", "attack"],
            )],
        ),
        (
            "брава такой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_second_lancemate", "attack"],
            )],
        ),
        (
            "что это такой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_third_lancemate", "attack"],
            )],
        ),
        (
            "что я такой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_third_lancemate", "attack"],
            )],
        ),
        (
            "чарль атакуй",
            vec![ExpectedCommand::compound(
                "order",
                &["to_third_lancemate", "attack"],
            )],
        ),
        (
            "чайли атакуй",
            vec![ExpectedCommand::compound(
                "order",
                &["to_third_lancemate", "attack"],
            )],
        ),
        (
            "чай бля такой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_third_lancemate", "attack"],
            )],
        ),
        (
            "что блядь такой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_third_lancemate", "attack"],
            )],
        ),
        (
            "чарлизовись этим",
            vec![ExpectedCommand::compound(
                "order",
                &["to_third_lancemate", "attack"],
            )],
        ),
        (
            "бравый чай займитесь этим",
            vec![ExpectedCommand::compound(
                "order",
                &[
                    "to_second_lancemate",
                    "attack",
                    "to_third_lancemate",
                    "attack",
                ],
            )],
        ),
        (
            "чайли тоже атакуй",
            vec![ExpectedCommand::compound(
                "order",
                &["to_third_lancemate", "attack"],
            )],
        ),
        (
            "чайля такой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_third_lancemate", "attack"],
            )],
        ),
        (
            "копьё такой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "а то я надо за мной",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "follow_me"],
            )],
        ),
        (
            "ответ за мной",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "follow_me"],
            )],
        ),
        (
            "ответьте за мной",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "follow_me"],
            )],
        ),
        (
            "что или это такой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_third_lancemate", "attack"],
            )],
        ),
        (
            "а ты за такой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "брал займись им",
            vec![ExpectedCommand::compound(
                "order",
                &["to_second_lancemate", "attack"],
            )],
        ),
        (
            "а ты а кто такой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "а ты а то такой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        // Incomplete phrases — should not match
        ("весь отряд", vec![]),
        ("первый", vec![]),
        ("атакуй", vec![]),
        (
            "отряд такой цель",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "чарли такой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_third_lancemate", "attack"],
            )],
        ),
        (
            "чёрда такой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_third_lancemate", "attack"],
            )],
        ),
        (
            "давай такой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_second_lancemate", "attack"],
            )],
        ),
        (
            "а то это такой цель",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "браво займись",
            vec![ExpectedCommand::compound(
                "order",
                &["to_second_lancemate", "attack"],
            )],
        ),
        // False positives
        ("альфа доложи обстановку", vec![]),
        ("брала что у нас на радах", vec![]),
        ("а тебя понял", vec![]),
        ("доложить я не понял", vec![]),
        ("противников не вижу", vec![]),
        ("сбер свои вещи на какой канал", vec![]),
        ("тут никого не было", vec![]),
        ("так достигли точки", vec![]),
        ("альфа посмотри что там", vec![]),
        ("брауз что у нас на радах", vec![]),
        ("это я что у нас на радах", vec![]),
        ("каких у тебя на сегоднястители", vec![]),
        ("афина", vec![]),
        ("тебя скопировать то", vec![]),
        ("так как у", vec![]),
        ("краше", vec![]),
        ("как дела погода отличная", vec![]),
        ("ой", vec![]),
        ("и прикольно так раздал приказа они там пошли", vec![]),
        ("ух уже начинают стрелять по мне", vec![]),
        ("ванила так я так и не что ему наверно", vec![]),
        (
            "что ж ниночка благодать с этим вот ещё шестой был шаг появился",
            vec![],
        ),
        (
            "я вообще хотел чтоб чарли выдержал позиция нолана а ты от все за мной",
            vec![],
        ),
        ("ну что это родной бион да получается", vec![]),
        ("сказал же будет ходить за мной все пошли за мной", vec![]),
        (
            "где тут был бравый чарля такой",
            vec![ExpectedCommand::compound(
                "order",
                &[
                    "to_second_lancemate",
                    "attack",
                    "to_third_lancemate",
                    "attack",
                ],
            )],
        ),
        (
            "привет прекратить огонь",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "toggle_fire"],
            )],
        ),
        (
            "пытает занять позицию",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "go_there"],
            )],
        ),
        (
            "давят занять позицию",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "go_there"],
            )],
        ),
        (
            "отрётся за мной",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "follow_me"],
            )],
        ),
        (
            "отдавят занять позицию",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "go_there"],
            )],
        ),
        (
            "а тогда занять позицию",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "go_there"],
            )],
        ),
        (
            "отдаёт занять позицию",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "go_there"],
            )],
        ),
        (
            "это яд за мной",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "follow_me"],
            )],
        ),
        (
            "а тогда звонил позицию",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "go_there"],
            )],
        ),
        (
            "и так отряд занять позицию",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "go_there"],
            )],
        ),
        (
            "итак отряд занять позицию",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "go_there"],
            )],
        ),
        (
            "слушай чарли атакуй цель",
            vec![ExpectedCommand::compound(
                "order",
                &["to_third_lancemate", "attack"],
            )],
        ),
        (
            "ой отряд атакуй",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "отряд атакуй цель пожалуйста",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "матвет занят позицию",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "go_there"],
            )],
        ),
        (
            "смотреться за мной",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "follow_me"],
            )],
        ),
        (
            "а ты отсю за мной",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "follow_me"],
            )],
        ),
        (
            "отряд сизомной",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "follow_me"],
            )],
        ),
        (
            "альфаноточку",
            vec![ExpectedCommand::compound(
                "order",
                &["to_first_lancemate", "go_there"],
            )],
        ),
        (
            "альфазаймисем",
            vec![ExpectedCommand::compound(
                "order",
                &["to_first_lancemate", "attack"],
            )],
        ),
        (
            "альфатакой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_first_lancemate", "attack"],
            )],
        ),
        (
            "альфатакуй",
            vec![ExpectedCommand::compound(
                "order",
                &["to_first_lancemate", "attack"],
            )],
        ),
        (
            "альфа атакуй",
            vec![ExpectedCommand::compound(
                "order",
                &["to_first_lancemate", "attack"],
            )],
        ),
        (
            "весь отряд уничтожить",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "чага атакуем",
            vec![ExpectedCommand::compound(
                "order",
                &["to_third_lancemate", "attack"],
            )],
        ),
        (
            "альфата конь",
            vec![ExpectedCommand::compound(
                "order",
                &["to_first_lancemate", "attack"],
            )],
        ),
        (
            "чезанять позицию",
            vec![ExpectedCommand::compound(
                "order",
                &["to_third_lancemate", "go_there"],
            )],
        ),
        (
            "и так отряд атакуй цель",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        ("и так отряд", vec![]),
        ("слушай отряд", vec![]),
    ];

    let mut failures = Vec::new();

    for (text, expected) in cases {
        let result = analyze_text(analyzer.as_ref(), text);
        let actual = to_expected(&result);

        if expected.is_empty() {
            if !result.is_empty() {
                failures.push(format!("expected no commands for {text:?}, got {actual:?}"));
            }
        } else {
            if result.is_empty() {
                failures.push(format!("expected at least one command for {text:?}"));
            } else if actual != *expected {
                failures.push(format!(
                    "for {text:?}: expected {expected:?}, got {actual:?}"
                ));
            }
        }
    }

    assert!(
        failures.is_empty(),
        "analyze_exact_phrases_from_profile failed cases:\n{}",
        failures.join("\n")
    );
}

#[test]
fn analyze_session_noise_phrases_from_profile() {
    let analyzer = mw5_analyzer_v3();
    let cases = [
        (
            "чай бля такой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_third_lancemate", "attack"],
            )],
        ),
        (
            "что блядь такой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_third_lancemate", "attack"],
            )],
        ),
        (
            "чарлизовись этим",
            vec![ExpectedCommand::compound(
                "order",
                &["to_third_lancemate", "attack"],
            )],
        ),
        (
            "бравый чай займитесь этим",
            vec![ExpectedCommand::compound(
                "order",
                &[
                    "to_second_lancemate",
                    "attack",
                    "to_third_lancemate",
                    "attack",
                ],
            )],
        ),
        (
            "чайли тоже атакуй",
            vec![ExpectedCommand::compound(
                "order",
                &["to_third_lancemate", "attack"],
            )],
        ),
    ];

    for (input, expected) in cases {
        let actual = to_expected(&analyze_text(analyzer.as_ref(), input));
        assert_eq!(actual, expected, "input: {input}");
    }
}

#[test]
fn phonetic_correction() {
    let analyzer = mw5_analyzer_v3();
    let result = analyze_text(analyzer.as_ref(), "весь отряд а такую");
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
fn no_false_positive_for_unrelated_phrase() {
    let analyzer = mw5_analyzer_v3();
    for text in [
        "привет мир сегодня отличный день",
        "ну что это родной бион да получается",
    ] {
        let result = analyze_text(analyzer.as_ref(), text);
        assert!(
            result.is_empty(),
            "expected no commands for {text:?}, got {:?}",
            to_expected(&result)
        );
    }
}

#[test]
fn analyze_words_compatibility() {
    let analyzer = mw5_analyzer_v3();
    let result = analyzer.analyze(&["отмена".into()]);
    assert_eq!(result.len(), 1);
    assert_eq!(result[0].schema_id, "cancel_order");
}

#[test]
fn selected_stt_confusion_phrases_match_expected() {
    let analyzer = mw5_analyzer_v3();
    let cases: &[(&str, Vec<ExpectedCommand>)] = &[
        (
            "а ты это такой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "ответ а такой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "ответ он такой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "кто-то такой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "а ты отка такой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "а ты от такой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "а тогда ты такой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "ответа такой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "это такой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "а ты отсе за мной",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "follow_me"],
            )],
        ),
        (
            "ответ атакуй",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "что у меня такой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_third_lancemate", "attack"],
            )],
        ),
        (
            "человек я такой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_third_lancemate", "attack"],
            )],
        ),
        ("и от атакуй", vec![]),
        (
            "что это такой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_third_lancemate", "attack"],
            )],
        ),
        (
            "что я такой",
            vec![ExpectedCommand::compound(
                "order",
                &["to_third_lancemate", "attack"],
            )],
        ),
        (
            "а то я надо за мной",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "follow_me"],
            )],
        ),
        (
            "даёт заменить позицию",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "go_there"],
            )],
        ),
        (
            "даёт занять позицию",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "go_there"],
            )],
        ),
        (
            "а то это такой цель",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "альф позависим",
            vec![ExpectedCommand::compound(
                "order",
                &["to_first_lancemate", "attack"],
            )],
        ),
        (
            "бравый чарли атакуйте",
            vec![ExpectedCommand::compound(
                "order",
                &[
                    "to_second_lancemate",
                    "attack",
                    "to_third_lancemate",
                    "attack",
                ],
            )],
        ),
        (
            "альфа альфа атакуйте",
            vec![ExpectedCommand::compound(
                "order",
                &["to_first_lancemate", "attack"],
            )],
        ),
        ("ой", vec![]),
        (
            "где тут был бравый чарля такой",
            vec![ExpectedCommand::compound(
                "order",
                &[
                    "to_second_lancemate",
                    "attack",
                    "to_third_lancemate",
                    "attack",
                ],
            )],
        ),
    ];

    for (text, expected) in cases {
        let result = analyze_text(analyzer.as_ref(), text);
        assert_eq!(
            to_expected(&result),
            *expected,
            "unexpected result for {text:?}"
        );
    }
}

#[test]
fn raw_analyzer_rejects_session_false_positives() {
    let analyzer = mw5_analyzer_v3_raw();
    for text in [
        "альфа доложи обстановку",
        "брала что у нас на радах",
        "а тебя понял",
        "доложить я не понял",
        "противников не вижу",
        "сбер свои вещи на какой канал",
        "тут никого не было",
        "так достигли точки",
        "альфа посмотри что там",
        "брауз что у нас на радах",
        "это я что у нас на радах",
        "каких у тебя на сегоднястители",
        "афина",
        "ой",
        "и прикольно так раздал приказа они там пошли",
        "ух уже начинают стрелять по мне",
        "ванила так я так и не что ему наверно",
        "что ж ниночка благодать с этим вот ещё шестой был шаг появился",
        "я вообще хотел чтоб чарли выдержал позиция нолана а ты от все за мной",
        "ну что это родной бион да получается",
        "сказал же будет ходить за мной все пошли за мной",
        "что-то никого не видно",
        "все от ауз уже руку отстрелили",
    ] {
        let result = analyze_text(&analyzer, text);
        assert!(
            result.is_empty(),
            "expected no commands for {text:?}, got {:?}",
            to_expected(&result)
        );
    }
}

#[test]
fn analyzer_is_fast() {
    let analyzer = mw5_analyzer_v3();

    let exact_phrases = [
        "весь отряд атакуй",
        "первый следуй за мной",
        "отмена команды",
        "переключить тепловизор",
    ];
    let start = std::time::Instant::now();
    for phrase in exact_phrases {
        let _ = analyze_text(analyzer.as_ref(), phrase);
    }
    let exact_elapsed = start.elapsed();
    let exact_budget_secs = if cfg!(debug_assertions) { 1.0 } else { 0.15 };
    assert!(
        exact_elapsed.as_secs_f64() < exact_budget_secs,
        "exact analysis took {exact_elapsed:?}, expected < {exact_budget_secs}s"
    );

    let fuzzy_phrases = ["весь отряд а такую", "первой следуй за мной"];
    let start = std::time::Instant::now();
    for phrase in fuzzy_phrases {
        let _ = analyze_text(analyzer.as_ref(), phrase);
    }
    let fuzzy_elapsed = start.elapsed();
    let fuzzy_budget_secs = if cfg!(debug_assertions) { 5.0 } else { 2.0 };
    assert!(
        fuzzy_elapsed.as_secs_f64() < fuzzy_budget_secs,
        "fuzzy analysis took {fuzzy_elapsed:?}, expected < {fuzzy_budget_secs}s"
    );
}

#[test]
fn execution_gate_rejects_long_utterance_low_coverage_for_compound() {
    let analyzer = mw5_analyzer_v3_raw();
    let gated = GatedCommandAnalyzer::new(
        Arc::new(analyzer),
        CommandExecutionGateConfig {
            enabled: true,
            long_utterance_min_words: 8,
            min_coverage_ratio: 0.65,
            max_extra_words: 3,
        },
    );

    let result = analyze_text(
        &gated,
        "так я вот смотрю ведь мы все тяговый отряду амок атакуем цель",
    );

    assert!(
        result.is_empty(),
        "expected gate to reject long low-coverage utterance, got {:?}",
        to_expected(&result)
    );
}

#[test]
fn execution_gate_allows_compact_compound_match() {
    let analyzer = mw5_analyzer_v3_raw();
    let gated = GatedCommandAnalyzer::new(
        Arc::new(analyzer),
        CommandExecutionGateConfig {
            enabled: true,
            long_utterance_min_words: 8,
            min_coverage_ratio: 0.65,
            max_extra_words: 3,
        },
    );

    let result = analyze_text(&gated, "отряд такой цель");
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
#[ignore = "DIAG: variation=весь город уничтожит phrase=весь отряд уничтожить score=0.888 span=4..7; needs compound internal-substitution penalty, not this PR"]
fn session_false_positive_ves_gorod_unichtozhit_needs_followup() {
    let analyzer = mw5_analyzer_v3();
    let result = analyze_text(
        analyzer.as_ref(),
        "да зараза он сейчас весь город уничтожит",
    );
    assert!(
        result.is_empty(),
        "expected no commands, got {:?}",
        to_expected(&result)
    );
}
