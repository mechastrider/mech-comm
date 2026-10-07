use super::*;
use crate::command::RussianPhoneticEncoder;
use mech_comm_application::dto::{Language, LanguageHandle};
use mech_comm_domain::CommandAction;

fn make_analyzer(nodes: Vec<CommandNode>) -> PhoneticCommandAnalyzerV3 {
    PhoneticCommandAnalyzerV3::new(
        Arc::new(RwLock::new(nodes)),
        LanguageHandle::new(Language::Ru),
        4,
        0.70,
        8,
        5,
        3,
    )
}

#[test]
fn language_switch_rebuilds_index_with_new_encoder() {
    let leaf = CommandNode::leaf(
        "attack",
        vec!["attack my target".into()],
        CommandAction::key_press("f1"),
        1,
        "",
    )
    .unwrap();
    let nodes = Arc::new(RwLock::new(vec![leaf]));
    let lang = LanguageHandle::new(Language::Ru);
    let analyzer =
        PhoneticCommandAnalyzerV3::new(Arc::clone(&nodes), lang.clone(), 4, 0.70, 8, 5, 3);

    // Same node tree, flipped language: fingerprint must differ and the
    // rebuilt index must use the English encoder ("ck" collapses to "k").
    let ru_fp = fingerprint_for(&nodes.read().unwrap(), Language::Ru);
    let en_fp = fingerprint_for(&nodes.read().unwrap(), Language::En);
    assert_ne!(ru_fp, en_fp);

    lang.set(Language::En);
    analyzer.ensure_index_current();
    let cache = analyzer.cache.read().unwrap();
    assert_eq!(cache.fingerprint, en_fp);
    assert!(cache
        .index
        .expanded_phrases
        .iter()
        .any(|p| p.phoneme_key.as_ref() == "atakmytarget"));
}

#[test]
fn expand_and_build_index_for_sequence() {
    let seq = CommandNode::sequence(
        "order",
        vec![
            CommandNode::leaf(
                "to_all",
                vec!["отряд".into(), "всем".into()],
                CommandAction::key_press("f1"),
                1,
                "",
            )
            .unwrap(),
            CommandNode::leaf(
                "attack",
                vec!["атакуй".into(), "огонь".into()],
                CommandAction::key_press("f2"),
                2,
                "",
            )
            .unwrap(),
        ],
    )
    .unwrap();

    let index = build_index(&[seq], &RussianPhoneticEncoder, Language::Ru);
    assert_eq!(index.expanded_phrases.len(), 4);
    assert!(index
        .expanded_phrases
        .iter()
        .enumerate()
        .any(|(i, _)| index.expanded_phrase(i).phrase == "отряд атакуй"));
}

#[test]
fn early_gate_rejects_long_significant_utterance() {
    let leaf = CommandNode::leaf(
        "fire",
        vec!["огонь".into()],
        CommandAction::key_press("f"),
        10,
        "",
    )
    .unwrap();
    let analyzer = make_analyzer(vec![leaf]);
    let result = analyzer.analyze(&[
        "цель".into(),
        "нужно".into(),
        "срочно".into(),
        "всем".into(),
        "подготовить".into(),
        "перехват".into(),
        "контакт".into(),
        "сейчас".into(),
        "быстро".into(),
    ]);
    assert!(result.is_empty());
}

#[test]
fn variations_merge_short_runs() {
    let tokens = vec![
        "а".into(),
        "то".into(),
        "яд".into(),
        "следуй".into(),
        "на".into(),
        "позицию".into(),
    ];
    let original_spans: Vec<(usize, usize)> = (0..tokens.len()).map(|idx| (idx, idx + 1)).collect();
    let ngram = Ngram {
        tokens: tokens[0..3].to_vec(),
        start_token: 0,
        end_token: 3,
        original_start: 0,
        original_end: 3,
    };
    let variations = PhoneticCommandAnalyzerV3::generate_variations_for_ngram(
        &tokens,
        &original_spans,
        &ngram,
        3,
        &RussianPhoneticEncoder,
        0,
    );
    assert!(variations
        .iter()
        .any(|v| v.text.split_whitespace().collect::<Vec<_>>() == vec!["ато", "яд", "следуй"]));
    assert!(variations
        .iter()
        .any(|v| v.text.split_whitespace().collect::<Vec<_>>() == vec!["а", "тояд", "следуй"]));
    assert!(variations
        .iter()
        .any(|v| v.text.split_whitespace().collect::<Vec<_>>() == vec!["атояд", "следуй", "на"]));
}

#[test]
fn retrieve_top_candidates_prefers_higher_similarity_then_priority() {
    let nodes = vec![
        CommandNode::leaf(
            "a",
            vec!["атака".into()],
            CommandAction::key_press("1"),
            1,
            "",
        )
        .unwrap(),
        CommandNode::leaf(
            "b",
            vec!["атакуй".into()],
            CommandAction::key_press("2"),
            5,
            "",
        )
        .unwrap(),
    ];
    let index = build_index(&nodes, &RussianPhoneticEncoder, Language::Ru);
    let top = PhoneticCommandAnalyzerV3::retrieve_top_candidates(
        &index,
        &RussianPhoneticEncoder.encode("атакуй"),
        1,
        2,
    );
    assert_eq!(top.len(), 2);
    assert_eq!(
        index
            .phrase_storage
            .leaf_ids(&index.expanded_phrases[top[0].expanded_idx])[0],
        "b"
    );
}

#[test]
fn input_variations_are_exact_deduplicated() {
    let nodes = vec![CommandNode::leaf(
        "attack",
        vec!["отряд атакуй".into()],
        CommandAction::key_press("1"),
        1,
        "",
    )
    .unwrap()];
    let index = build_index(&nodes, &RussianPhoneticEncoder, Language::Ru);
    let tokens = vec!["ответ".into(), "атакуй".into()];
    let original_spans: Vec<(usize, usize)> = (0..tokens.len()).map(|idx| (idx, idx + 1)).collect();

    let output = PhoneticCommandAnalyzerV3::generate_input_variations_with_stats(
        &index,
        &tokens,
        &original_spans,
        4,
        3,
        &RussianPhoneticEncoder,
    );
    let mut seen = HashSet::new();
    for variation in &output.variations {
        assert!(seen.insert(VariationKey::from(variation)));
    }
    assert_eq!(output.stats.final_variations, output.variations.len());
}

#[test]
fn optimized_retrieval_matches_bruteforce_order() {
    let nodes = vec![
        CommandNode::leaf(
            "low_priority",
            vec!["атакуй".into()],
            CommandAction::key_press("1"),
            1,
            "",
        )
        .unwrap(),
        CommandNode::leaf(
            "high_priority",
            vec!["атака".into()],
            CommandAction::key_press("2"),
            5,
            "",
        )
        .unwrap(),
        CommandNode::leaf(
            "longer",
            vec!["атакуй цель".into()],
            CommandAction::key_press("3"),
            3,
            "",
        )
        .unwrap(),
        CommandNode::leaf(
            "far",
            vec!["переключить тепловизор".into()],
            CommandAction::key_press("4"),
            10,
            "",
        )
        .unwrap(),
    ];
    let index = build_index(&nodes, &RussianPhoneticEncoder, Language::Ru);
    let query = RussianPhoneticEncoder.encode("атакуй");

    let optimized = PhoneticCommandAnalyzerV3::retrieve_top_candidates(&index, &query, 1, 3);
    let brute = PhoneticCommandAnalyzerV3::retrieve_top_candidates_bruteforce(&index, &query, 1, 3);

    let optimized_ids: Vec<&str> = optimized
        .iter()
        .map(|candidate| {
            index
                .phrase_storage
                .leaf_ids(&index.expanded_phrases[candidate.expanded_idx])[0]
                .as_str()
        })
        .collect();
    let brute_ids: Vec<&str> = brute
        .iter()
        .map(|candidate| {
            index
                .phrase_storage
                .leaf_ids(&index.expanded_phrases[candidate.expanded_idx])[0]
                .as_str()
        })
        .collect();

    assert_eq!(optimized_ids, brute_ids);
}

#[test]
fn greedy_selects_best_scored_candidate() {
    let nodes = vec![
        CommandNode::leaf(
            "night_vision",
            vec!["переключить ночное видение".into()],
            CommandAction::key_press("n"),
            1,
            "",
        )
        .unwrap(),
        CommandNode::leaf(
            "thermovision",
            vec!["переключить тепловизор".into()],
            CommandAction::key_press("t"),
            1,
            "",
        )
        .unwrap(),
    ];
    let analyzer = make_analyzer(nodes);
    let result = analyzer.analyze(&["переключить".into(), "ночновидение".into()]);
    assert_eq!(result.len(), 1);
    assert_eq!(result[0].schema_id, "night_vision");
}

#[test]
fn flat_multiword_requires_action_anchor() {
    let nodes = vec![CommandNode::leaf(
        "call_fighter",
        vec![
            "вызываю истребитель".into(),
            "запрашиваю истребитель".into(),
        ],
        CommandAction::key_press("numpad3"),
        1,
        "",
    )
    .unwrap()];
    let analyzer = make_analyzer(nodes);

    assert!(
        analyzer.analyze(&["истребитель".into()]).is_empty(),
        "object-only n-gram must not match a two-word command"
    );
    assert!(
        analyzer
            .analyze(&["захватили".into(), "истребитель".into()])
            .is_empty(),
        "equal-length suffix must not match without the action verb"
    );

    let called = analyzer.analyze(&["вызываю".into(), "истребитель".into()]);
    assert_eq!(called.len(), 1);
    assert_eq!(called[0].schema_id, "call_fighter");

    let requested = analyzer.analyze(&["запрашиваю".into(), "истребитель".into()]);
    assert_eq!(requested.len(), 1);
    assert_eq!(requested[0].schema_id, "call_fighter");
}

#[test]
fn normalize_folds_yo_to_e() {
    let a = PhoneticCommandAnalyzerV3::normalize_source_text("Чёрда даёт копьё");
    let b = PhoneticCommandAnalyzerV3::normalize_source_text("Черда дает копье");
    assert_eq!(a, b);
    assert!(!a.contains('ё'));
}
