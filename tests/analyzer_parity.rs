//! Parity regression tests for the phonetic command analyzer.
//!
//! Reads `tests/parity/expected.json` (historical snapshot of analyzer outputs) and
//! compares current Rust analyzer results against that snapshot.

use std::path::Path;

use mech_comm_application::ports::CommandAnalyzer;
use mech_comm_domain::{CommandAction, CommandSchema};
use mech_comm_infrastructure::command::{
    PhoneticCommandAnalyzer, PhoneticEncoder, RussianPhoneticEncoder,
};
use serde::Deserialize;

#[derive(Deserialize)]
struct ParityData {
    phoneme_encoding: Vec<PhonemeEntry>,
    levenshtein_pairs: Vec<LevenshteinEntry>,
    test_cases: Vec<TestCase>,
}

#[derive(Deserialize)]
struct PhonemeEntry {
    input: String,
    actual_phonemes: String,
}

#[derive(Deserialize)]
struct LevenshteinEntry {
    s1: String,
    s2: String,
    similarity: f32,
}

#[derive(Deserialize)]
struct TestCase {
    label: String,
    input: Vec<String>,
    expected_commands: Vec<ExpectedCommand>,
}

#[derive(Deserialize)]
struct ExpectedCommand {
    schema_id: String,
    confidence: f32,
    #[allow(dead_code)]
    source_text: String,
}

fn load_parity_data() -> ParityData {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("parity")
        .join("expected.json");
    let content = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
    serde_json::from_str(&content).unwrap_or_else(|e| panic!("failed to parse expected.json: {e}"))
}

fn parity_schemas() -> Vec<CommandSchema> {
    vec![
        CommandSchema::new(
            "fire",
            vec!["огонь".into(), "стрелять".into(), "открыть огонь".into()],
            CommandAction::key_press("f"),
            10,
            "Fire",
        )
        .unwrap(),
        CommandSchema::new(
            "reload",
            vec!["перезарядка".into(), "перезарядить".into()],
            CommandAction::key_press("r"),
            10,
            "Reload",
        )
        .unwrap(),
        CommandSchema::new(
            "attack",
            vec!["атакуй".into(), "атака".into()],
            CommandAction::key_press("a"),
            10,
            "Attack",
        )
        .unwrap(),
        CommandSchema::new(
            "brake",
            vec!["тормоз".into(), "стоп".into()],
            CommandAction::key_hold("b", 200).unwrap(),
            5,
            "Brake",
        )
        .unwrap(),
        CommandSchema::new(
            "jump",
            vec!["прыжок".into(), "прыгай".into()],
            CommandAction::key_press("space"),
            8,
            "Jump",
        )
        .unwrap(),
        CommandSchema::new(
            "cancel",
            vec!["отмена".into(), "отбой".into()],
            CommandAction::key_press("escape"),
            15,
            "Cancel",
        )
        .unwrap(),
    ]
}

fn create_parity_analyzer() -> PhoneticCommandAnalyzer {
    PhoneticCommandAnalyzer::new_flat_only(parity_schemas(), Box::new(RussianPhoneticEncoder), 0.70)
}

#[test]
fn phoneme_encoding_parity() {
    let data = load_parity_data();
    let encoder = RussianPhoneticEncoder;
    let mut mismatches = Vec::new();

    for entry in &data.phoneme_encoding {
        let rust_phonemes = encoder.encode(&entry.input);
        if rust_phonemes != entry.actual_phonemes {
            mismatches.push(format!(
                "input='{}': rust='{}', python='{}'",
                entry.input, rust_phonemes, entry.actual_phonemes
            ));
        }
    }

    assert!(
        mismatches.is_empty(),
        "Phoneme encoding mismatches:\n{}",
        mismatches.join("\n")
    );
}

#[test]
fn levenshtein_similarity_parity() {
    use mech_comm_infrastructure::command::levenshtein_similarity;

    let data = load_parity_data();
    let tolerance = 0.001;
    let mut mismatches = Vec::new();

    for entry in &data.levenshtein_pairs {
        let rust_sim = levenshtein_similarity(&entry.s1, &entry.s2);
        let diff = (rust_sim - entry.similarity).abs();
        if diff > tolerance {
            mismatches.push(format!(
                "('{}','{}'): rust={:.6}, python={:.6}, diff={:.6}",
                entry.s1, entry.s2, rust_sim, entry.similarity, diff
            ));
        }
    }

    assert!(
        mismatches.is_empty(),
        "Levenshtein similarity mismatches:\n{}",
        mismatches.join("\n")
    );
}

#[test]
fn command_analyzer_parity() {
    let data = load_parity_data();
    let analyzer = create_parity_analyzer();
    let confidence_tolerance = 0.005;
    let mut mismatches = Vec::new();

    for tc in &data.test_cases {
        let words: Vec<String> = tc.input.clone();
        let rust_results = analyzer.analyze(&words);

        let expected = &tc.expected_commands;

        if rust_results.len() != expected.len() {
            mismatches.push(format!(
                "[{}] count mismatch: rust={}, python={}",
                tc.label,
                rust_results.len(),
                expected.len()
            ));
            continue;
        }

        for (i, (rust_cmd, exp)) in rust_results.iter().zip(expected.iter()).enumerate() {
            if rust_cmd.schema_id != exp.schema_id {
                mismatches.push(format!(
                    "[{}][{}] schema_id: rust='{}', python='{}'",
                    tc.label, i, rust_cmd.schema_id, exp.schema_id
                ));
            }
            let conf_diff = (rust_cmd.confidence - exp.confidence).abs();
            if conf_diff > confidence_tolerance {
                mismatches.push(format!(
                    "[{}][{}] confidence: rust={:.6}, python={:.6}, diff={:.6}",
                    tc.label, i, rust_cmd.confidence, exp.confidence, conf_diff
                ));
            }
        }
    }

    assert!(
        mismatches.is_empty(),
        "Command analyzer parity failures:\n{}",
        mismatches.join("\n")
    );
}

#[test]
fn command_count_match_rate() {
    let data = load_parity_data();
    let analyzer = create_parity_analyzer();
    let mut total_cases = 0usize;
    let mut matching_cases = 0usize;

    for tc in &data.test_cases {
        let words: Vec<String> = tc.input.clone();
        let rust_results = analyzer.analyze(&words);
        total_cases += 1;
        if rust_results.len() == tc.expected_commands.len() {
            matching_cases += 1;
        }
    }

    let match_rate = matching_cases as f32 / total_cases as f32 * 100.0;
    assert!(
        match_rate >= 95.0,
        "Command count match rate {:.1}% ({} of {}) is below 95% threshold",
        match_rate,
        matching_cases,
        total_cases
    );
}
