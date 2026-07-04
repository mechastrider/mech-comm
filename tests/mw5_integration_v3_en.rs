//! Integration tests for PhoneticCommandAnalyzerV3 with the English
//! MW5 Mercenaries profile (`mw5mercs.default.en.json`).
//!
//! English counterpart of `mw5_integration_v3.rs`: input is recognized
//! text, output is the commands that would actually execute (or the
//! expected block by the execution gate).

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

fn en_repo() -> JsonProfileRepository {
    JsonProfileRepository::with_language(profiles_dir(), LanguageHandle::new(Language::En))
}

fn mw5_analyzer_v3_en_raw() -> PhoneticCommandAnalyzerV3 {
    let repo = en_repo();
    let profile_nodes = repo
        .load_profile_nodes("mw5mercs.default")
        .expect("load mw5mercs.default English profile nodes");

    let all_nodes = merge_nodes_with_system(profile_nodes, Language::En);
    let analyzer_config = AppConfig::default().command_analyzer;

    PhoneticCommandAnalyzerV3::new(
        Arc::new(RwLock::new(all_nodes)),
        LanguageHandle::new(Language::En),
        analyzer_config.max_ngram_length,
        analyzer_config.min_confidence,
        analyzer_config.v3.early_gate_max_words,
        analyzer_config.v3.top_n,
        analyzer_config.v3.short_word_max_len,
    )
}

fn mw5_analyzer_v3_en() -> Arc<dyn CommandAnalyzer> {
    let raw: Arc<dyn CommandAnalyzer> = Arc::new(mw5_analyzer_v3_en_raw());
    let gate: CommandExecutionGateConfig = AppConfig::default().command_analyzer.execution_gate;
    Arc::new(GatedCommandAnalyzer::new(raw, gate))
}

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
fn english_profile_nodes_match_russian_structure() {
    let en = en_repo()
        .load_profile_nodes("mw5mercs.default")
        .expect("load EN profile");
    let ru =
        JsonProfileRepository::with_language(profiles_dir(), LanguageHandle::new(Language::Ru))
            .load_profile_nodes("mw5mercs.default")
            .expect("load RU profile");
    assert_eq!(all_node_ids(&en), all_node_ids(&ru));
}

#[test]
fn analyze_exact_english_phrases_from_profile() {
    let analyzer = mw5_analyzer_v3_en();

    let cases: &[(&str, Vec<ExpectedCommand>)] = &[
        // System commands (English variants)
        (
            "unmute comms",
            vec![ExpectedCommand::simple("unmute comms")],
        ),
        ("mute comms", vec![ExpectedCommand::simple("mute comms")]),
        (
            "disable microphone",
            vec![ExpectedCommand::simple("disable microphone")],
        ),
        // Simple commands (top-level)
        ("toggle override", vec![ExpectedCommand::simple("overheat")]),
        (
            "override shutdown",
            vec![ExpectedCommand::simple("overheat")],
        ),
        (
            "toggle night vision",
            vec![ExpectedCommand::simple("night_vision")],
        ),
        (
            "toggle thermal vision",
            vec![ExpectedCommand::simple("thermovision")],
        ),
        ("toggle headlights", vec![ExpectedCommand::simple("light")]),
        (
            "cancel order",
            vec![ExpectedCommand::simple("cancel_order")],
        ),
        ("belay that", vec![ExpectedCommand::simple("cancel_order")]),
        (
            "air strike mode",
            vec![ExpectedCommand::simple("air_strike_mode")],
        ),
        // Compound orders: subject + directive
        (
            "everyone attack my target",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "all lance attack my target",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "all units engage my target",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "everyone follow me",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "follow_me"],
            )],
        ),
        (
            "all lance form up on me",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "follow_me"],
            )],
        ),
        (
            "everyone hold position",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "go_there"],
            )],
        ),
        (
            "everyone cease fire",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "toggle_fire"],
            )],
        ),
        (
            "alpha attack my target",
            vec![ExpectedCommand::compound(
                "order",
                &["to_first_lancemate", "attack"],
            )],
        ),
        (
            "bravo follow me",
            vec![ExpectedCommand::compound(
                "order",
                &["to_second_lancemate", "follow_me"],
            )],
        ),
        (
            "charlie hold position",
            vec![ExpectedCommand::compound(
                "order",
                &["to_third_lancemate", "go_there"],
            )],
        ),
        (
            "lancemate one cease fire",
            vec![ExpectedCommand::compound(
                "order",
                &["to_first_lancemate", "toggle_fire"],
            )],
        ),
        // Multi-subject fan-out: the directive repeats per subject
        (
            "alpha and bravo attack my target",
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
            "alpha bravo and charlie follow me",
            vec![ExpectedCommand::compound(
                "order",
                &[
                    "to_first_lancemate",
                    "follow_me",
                    "to_second_lancemate",
                    "follow_me",
                    "to_third_lancemate",
                    "follow_me",
                ],
            )],
        ),
    ];

    let mut failures = Vec::new();
    for (input, expected) in cases {
        let got = to_expected(&analyze_text(analyzer.as_ref(), input));
        if &got != expected {
            failures.push(format!("{input:?}: expected {expected:?}, got {got:?}"));
        }
    }
    assert!(
        failures.is_empty(),
        "{} case(s) failed:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn analyze_english_phonetic_approximations() {
    let analyzer = mw5_analyzer_v3_en();

    // Realistic STT near-misses: homophones and light distortions.
    let cases: &[(&str, Vec<ExpectedCommand>)] = &[
        (
            "toggle nite vision",
            vec![ExpectedCommand::simple("night_vision")],
        ),
        (
            "everyone atack my target",
            vec![ExpectedCommand::compound(
                "order",
                &["to_all_lance", "attack"],
            )],
        ),
        (
            "alfa attack my target",
            vec![ExpectedCommand::compound(
                "order",
                &["to_first_lancemate", "attack"],
            )],
        ),
    ];

    let mut failures = Vec::new();
    for (input, expected) in cases {
        let got = to_expected(&analyze_text(analyzer.as_ref(), input));
        if &got != expected {
            failures.push(format!("{input:?}: expected {expected:?}, got {got:?}"));
        }
    }
    assert!(
        failures.is_empty(),
        "{} case(s) failed:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn no_false_positive_for_unrelated_english_phrase() {
    let analyzer = mw5_analyzer_v3_en();
    for input in [
        "hello there general",
        "what a wonderful day outside",
        "i think we should grab lunch",
    ] {
        let got = analyze_text(analyzer.as_ref(), input);
        assert!(
            got.is_empty(),
            "unrelated phrase {input:?} unexpectedly matched: {got:?}"
        );
    }
}

#[test]
fn execution_gate_blocks_long_noisy_english_utterance() {
    let analyzer = mw5_analyzer_v3_en();
    // A command buried in a long conversational utterance must be blocked.
    let got = analyze_text(
        analyzer.as_ref(),
        "so anyway i was thinking maybe later we could possibly tell everyone attack my target or something",
    );
    assert!(
        got.is_empty(),
        "long noisy utterance should be gated, got {got:?}"
    );
}

#[test]
fn every_english_leaf_matches_its_primary_phrase() {
    let repo = en_repo();
    let nodes = repo
        .load_profile_nodes("mw5mercs.default")
        .expect("load EN profile");
    let analyzer = mw5_analyzer_v3_en();

    // Top-level leaves: their first phrase variation must resolve to the leaf id.
    let mut failures = Vec::new();
    for node in &nodes {
        if let CommandNode::Leaf {
            id,
            phrase_variations,
            ..
        } = node
        {
            let Some(phrase) = phrase_variations.first() else {
                continue;
            };
            let got = to_expected(&analyze_text(analyzer.as_ref(), phrase));
            if got != vec![ExpectedCommand::simple(id.clone())] {
                failures.push(format!("{id}: phrase {phrase:?} got {got:?}"));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} leaf primary phrase(s) failed:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
