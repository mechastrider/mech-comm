use std::cmp::Ordering;
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::collections::HashSet;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, RwLock};

use mech_comm_application::ports::CommandAnalyzer;
use mech_comm_domain::{
    CommandNode, CompoundRecognizedCommand, RecognizedCommand, SubjectDirectiveDirective,
    SubjectDirectiveSubject,
};

use super::phonetic_encoder::{levenshtein_similarity, PhoneticEncoder};

const DEFAULT_MAX_NGRAM: usize = 4;
const DEFAULT_EARLY_GATE_MAX_WORDS: usize = 8;
const DEFAULT_TOP_N: usize = 5;
const DEFAULT_SHORT_WORD_MAX_LEN: usize = 3;
const DEFAULT_MAX_MERGED_CHARS: usize = 10;
const SLOT_SUBJECT_MIN_SIMILARITY: f32 = 0.60;
const SLOT_SUBJECT_MIN_COMPONENT_SIMILARITY: f32 = 0.55;
const SLOT_SUBJECT_MIN_MARGIN: f32 = 0.08;
const SLOT_DIRECTIVE_CONTEXT_MIN_SIMILARITY: f32 = 0.82;
const SLOT_DIRECTIVE_NOISE_DROP_MIN_SIMILARITY: f32 = 0.65;
const SLOT_SUBJECT_MIN_TOKEN_CHARS: usize = 4;
const SHORT_SUBJECT_DIRECTIVE_MAX_WORDS: usize = 3;
const SHORT_SUBJECT_DIRECTIVE_MIN_TEXT_SIMILARITY: f32 = 0.82;
const SHORT_SUBJECT_DIRECTIVE_MIN_PHONEME_SIMILARITY: f32 = 0.82;
const CLEAN_SUBSPAN_MIN_FINAL_SCORE: f32 = 0.92;
const CLEAN_SUBSPAN_MIN_SIMILARITY: f32 = 0.92;
const SLOT_SUBJECT_SHORT_MIN_TOKEN_CHARS: usize = 3;
const SLOT_SUBJECT_SHORT_MAX_TOKEN_CHARS: usize = 3;
const SLOT_SUBJECT_SHORT_MIN_SIMILARITY: f32 = 0.49;
const SLOT_SUBJECT_SHORT_MIN_COMPONENT_SIMILARITY: f32 = 0.39;
const SLOT_SUBJECT_SHORT_MIN_MARGIN: f32 = 0.0;
const INTERNAL_NOISE_DROP_MAX_TOKENS: usize = 4;

struct SttConfusionPattern {
    from: &'static [&'static str],
    to: &'static [&'static str],
}

const STT_CONFUSION_PATTERNS: &[SttConfusionPattern] = &[
    SttConfusionPattern {
        from: &["ответ"],
        to: &["отряд"],
    },
    SttConfusionPattern {
        from: &["он", "такой"],
        to: &["атакуй"],
    },
    SttConfusionPattern {
        from: &["кто-то"],
        to: &["отряд"],
    },
    SttConfusionPattern {
        from: &["кто", "то"],
        to: &["отряд"],
    },
    SttConfusionPattern {
        from: &["а", "ты", "отка"],
        to: &["отряд"],
    },
    SttConfusionPattern {
        from: &["а", "ты", "от"],
        to: &["отряд"],
    },
    SttConfusionPattern {
        from: &["что", "у", "меня"],
        to: &["чарли"],
    },
    SttConfusionPattern {
        from: &["человек", "я"],
        to: &["чарли"],
    },
    SttConfusionPattern {
        from: &["ответа", "такой"],
        to: &["отряд", "атакуй"],
    },
    SttConfusionPattern {
        from: &["отведа", "такой"],
        to: &["отряд", "атакуй"],
    },
    SttConfusionPattern {
        from: &["что", "или", "это", "такой"],
        to: &["чарли", "атакуй"],
    },
    SttConfusionPattern {
        from: &["что", "это", "такой"],
        to: &["чарли", "атакуй"],
    },
    SttConfusionPattern {
        from: &["чёрда", "такой"],
        to: &["чарли", "атакуй"],
    },
    SttConfusionPattern {
        from: &["черда", "такой"],
        to: &["чарли", "атакуй"],
    },
    SttConfusionPattern {
        from: &["давай", "такой"],
        to: &["браво", "атакуй"],
    },
    SttConfusionPattern {
        from: &["это", "такой"],
        to: &["отряд", "атакуй"],
    },
    SttConfusionPattern {
        from: &["а", "ты", "отсе"],
        to: &["отряд", "все"],
    },
    SttConfusionPattern {
        from: &["а", "тогда", "ты", "такой"],
        to: &["отряд", "атакуй"],
    },
    SttConfusionPattern {
        from: &["альф"],
        to: &["альфа"],
    },
    SttConfusionPattern {
        from: &["позависим"],
        to: &["займись", "им"],
    },
    SttConfusionPattern {
        from: &["а", "ты", "это"],
        to: &["отряд"],
    },
    SttConfusionPattern {
        from: &["а", "даёт"],
        to: &["отряд"],
    },
    SttConfusionPattern {
        from: &["а", "дает"],
        to: &["отряд"],
    },
    SttConfusionPattern {
        from: &["даёт", "заменить"],
        to: &["отряд", "занять"],
    },
    SttConfusionPattern {
        from: &["дает", "заменить"],
        to: &["отряд", "занять"],
    },
    SttConfusionPattern {
        from: &["даёт", "занять"],
        to: &["отряд", "занять"],
    },
    SttConfusionPattern {
        from: &["дает", "занять"],
        to: &["отряд", "занять"],
    },
    SttConfusionPattern {
        from: &["а", "то", "я"],
        to: &["отряд"],
    },
    SttConfusionPattern {
        from: &["а", "то", "это"],
        to: &["отряд"],
    },
    SttConfusionPattern {
        from: &["ответ", "а"],
        to: &["отряд"],
    },
    SttConfusionPattern {
        from: &["ответ", "за"],
        to: &["отряд", "за"],
    },
    SttConfusionPattern {
        from: &["ответьте", "за"],
        to: &["отряд", "за"],
    },
    SttConfusionPattern {
        from: &["а", "ты", "за"],
        to: &["отряд"],
    },
    SttConfusionPattern {
        from: &["а", "ты", "а", "кто"],
        to: &["отряд"],
    },
    SttConfusionPattern {
        from: &["а", "ты", "а", "то"],
        to: &["отряд"],
    },
    SttConfusionPattern {
        from: &["брал"],
        to: &["браво"],
    },
    SttConfusionPattern {
        from: &["бравый"],
        to: &["браво"],
    },
    SttConfusionPattern {
        from: &["чарля"],
        to: &["чарли"],
    },
    SttConfusionPattern {
        from: &["альфа", "альфа"],
        to: &["альфа"],
    },
    SttConfusionPattern {
        from: &["браво", "браво"],
        to: &["браво"],
    },
    SttConfusionPattern {
        from: &["чарли", "чарли"],
        to: &["чарли"],
    },
    SttConfusionPattern {
        from: &["что", "или", "это"],
        to: &["чарли"],
    },
    SttConfusionPattern {
        from: &["что", "это"],
        to: &["чарли"],
    },
    SttConfusionPattern {
        from: &["что", "я"],
        to: &["чарли"],
    },
    SttConfusionPattern {
        from: &["привет", "прекратить"],
        to: &["отряд", "прекратить"],
    },
    SttConfusionPattern {
        from: &["пытает", "занять"],
        to: &["отряд", "занять"],
    },
    SttConfusionPattern {
        from: &["давят", "занять"],
        to: &["отряд", "занять"],
    },
    SttConfusionPattern {
        from: &["матвет", "занят", "позицию"],
        to: &["отряд", "занять", "позицию"],
    },
    SttConfusionPattern {
        from: &["смотреться", "за"],
        to: &["отряд", "за"],
    },
    SttConfusionPattern {
        from: &["а", "ты", "отсю"],
        to: &["отряд", "все"],
    },
    SttConfusionPattern {
        from: &["альфаноточку"],
        to: &["альфа", "на", "точку"],
    },
];

const SLOT_SUBJECT_CONFUSION_PATTERNS: &[SttConfusionPattern] = &[SttConfusionPattern {
    from: &["это", "я"],
    to: &["отряд"],
}];

fn is_stop_like_token(token: &str, short_word_max_len: usize) -> bool {
    if token.chars().count() <= short_word_max_len {
        return true;
    }

    matches!(
        token,
        "когда"
            | "который"
            | "которые"
            | "между"
            | "вроде"
            | "чтобы"
            | "чтоб"
            | "потом"
            | "такой"
            | "такая"
            | "такие"
            | "тоже"
            | "типа"
            | "просто"
            | "вообще"
    )
}

#[derive(Clone)]
struct NodeExpansion {
    phrase_parts: Vec<String>,
    leaf_ids: Vec<String>,
    leaf_phrases: Vec<Vec<String>>,
    reject_subject_context_outside_span: bool,
}

#[derive(Clone)]
struct SubjectPhraseExpansion {
    id: String,
    phrase_parts: Vec<String>,
    groups: Vec<String>,
    can_combine: bool,
    has_action: bool,
}

struct DirectivePhraseExpansion {
    id: String,
    phrase_parts: Vec<String>,
    allowed_subject_groups: Vec<String>,
}

#[derive(Clone)]
struct SlotPhrase {
    tokens: Vec<String>,
    text_no_spaces: String,
    phonemes: String,
}

struct ExpandedPhrase {
    phrase: String,
    phrase_no_spaces: String,
    phoneme_key: String,
    root_id: String,
    root_priority: u32,
    leaf_ids: Vec<String>,
    leaf_phrases: Vec<Vec<String>>,
    word_count: usize,
    reject_subject_context_outside_span: bool,
}

struct CommandIndex {
    expanded_phrases: Vec<ExpandedPhrase>,
    expanded_by_word_count: HashMap<usize, Vec<usize>>,
    subject_directive_context_tokens: HashSet<String>,
    subject_directive_context_alias_tokens: HashSet<String>,
    subject_slot_phrases: Vec<SlotPhrase>,
    directive_slot_phrases: Vec<SlotPhrase>,
}

struct IndexCache {
    fingerprint: u64,
    index: CommandIndex,
}

struct Ngram {
    tokens: Vec<String>,
    start_token: usize,
    end_token: usize,
    original_start: usize,
    original_end: usize,
}

struct Variation {
    text: String,
    text_no_spaces: String,
    phonemes: String,
    segment_count: usize,
    original_start: usize,
    original_end: usize,
    confusion_count: usize,
}

#[derive(Clone)]
struct TokenHypothesis {
    tokens: Vec<String>,
    spans: Vec<(usize, usize)>,
    confusion_count: usize,
}

struct RetrievedCandidate {
    expanded_idx: usize,
    phoneme_similarity: f32,
}

struct ScoredCandidate {
    expanded_idx: usize,
    score: ScoreBreakdown,
    original_start: usize,
    original_end: usize,
    variation_text: String,
}

struct AnalyzeOutput {
    flat: Vec<RecognizedCommand>,
    compound: Vec<CompoundRecognizedCommand>,
}

#[derive(Clone, Copy, Debug)]
struct LeafSupport {
    average_similarity: f32,
    min_similarity: f32,
    average_completeness: f32,
}

#[derive(Clone, Copy, Debug)]
struct LeafPartitionScore {
    similarity_sum: f32,
    min_similarity: f32,
    completeness_sum: f32,
}

#[derive(Clone, Copy, Debug)]
struct ScoreBreakdown {
    final_score: f32,
    phoneme_similarity: f32,
    text_similarity: f32,
    length_similarity: f32,
    leaf_similarity: f32,
    leaf_min_similarity: f32,
    leaf_completeness: f32,
    confusion_penalty: f32,
}

fn hash_command_tree(nodes: &[CommandNode], hasher: &mut DefaultHasher) {
    for node in nodes {
        hash_node(node, hasher);
    }
}

fn hash_node(node: &CommandNode, hasher: &mut DefaultHasher) {
    match node {
        CommandNode::Leaf {
            id,
            phrase_variations,
            priority,
            ..
        } => {
            0u8.hash(hasher);
            id.hash(hasher);
            priority.hash(hasher);
            for p in phrase_variations {
                p.hash(hasher);
            }
        }
        CommandNode::Sequence { id, children } => {
            1u8.hash(hasher);
            id.hash(hasher);
            hash_command_tree(children, hasher);
        }
        CommandNode::OneOf { id, children } => {
            2u8.hash(hasher);
            id.hash(hasher);
            hash_command_tree(children, hasher);
        }
        CommandNode::SubjectDirective {
            id,
            max_subjects,
            subject_noise_words,
            subjects,
            directives,
        } => {
            3u8.hash(hasher);
            id.hash(hasher);
            max_subjects.hash(hasher);
            for word in subject_noise_words {
                word.hash(hasher);
            }
            for subject in subjects {
                subject.id.hash(hasher);
                subject.priority.hash(hasher);
                subject.can_combine.hash(hasher);
                for phrase in &subject.phrase_variations {
                    phrase.hash(hasher);
                }
                for group in &subject.groups {
                    group.hash(hasher);
                }
            }
            for directive in directives {
                directive.id.hash(hasher);
                directive.priority.hash(hasher);
                for phrase in &directive.phrase_variations {
                    phrase.hash(hasher);
                }
                for group in &directive.allowed_subject_groups {
                    group.hash(hasher);
                }
            }
        }
    }
}

fn fingerprint_nodes(nodes: &[CommandNode]) -> u64 {
    let mut h = DefaultHasher::new();
    nodes.len().hash(&mut h);
    hash_command_tree(nodes, &mut h);
    h.finish()
}

fn node_id_and_priority(node: &CommandNode) -> (String, u32) {
    match node {
        CommandNode::Leaf { id, priority, .. } => (id.clone(), *priority),
        CommandNode::Sequence { id, children } | CommandNode::OneOf { id, children } => {
            let max_prio = children
                .iter()
                .map(|c| node_id_and_priority(c).1)
                .max()
                .unwrap_or(0);
            (id.clone(), max_prio)
        }
        CommandNode::SubjectDirective {
            id,
            subjects,
            directives,
            ..
        } => {
            let max_prio = subjects
                .iter()
                .map(|s| s.priority)
                .chain(directives.iter().map(|d| d.priority))
                .max()
                .unwrap_or(0);
            (id.clone(), max_prio)
        }
    }
}

fn phrase_words(phrase: &str) -> Vec<String> {
    phrase.split_whitespace().map(String::from).collect()
}

fn slot_phrase_from_words(words: Vec<String>, encoder: &dyn PhoneticEncoder) -> Option<SlotPhrase> {
    if words.is_empty() {
        return None;
    }

    let text_no_spaces = words.join("");
    let phonemes = encoder.encode(&text_no_spaces);
    Some(SlotPhrase {
        tokens: words,
        text_no_spaces,
        phonemes,
    })
}

fn subject_phrase_expansions(subject: &SubjectDirectiveSubject) -> Vec<SubjectPhraseExpansion> {
    subject
        .phrase_variations
        .iter()
        .map(|phrase| SubjectPhraseExpansion {
            id: subject.id.clone(),
            phrase_parts: phrase_words(phrase),
            groups: subject.groups.clone(),
            can_combine: subject.can_combine,
            has_action: subject.action.is_some(),
        })
        .filter(|expansion| !expansion.phrase_parts.is_empty())
        .collect()
}

fn directive_phrase_expansions(
    directive: &SubjectDirectiveDirective,
) -> Vec<DirectivePhraseExpansion> {
    directive
        .phrase_variations
        .iter()
        .map(|phrase| DirectivePhraseExpansion {
            id: directive.id.clone(),
            phrase_parts: phrase_words(phrase),
            allowed_subject_groups: directive.allowed_subject_groups.clone(),
        })
        .filter(|expansion| !expansion.phrase_parts.is_empty())
        .collect()
}

fn directive_allows_subject(
    directive: &DirectivePhraseExpansion,
    subject: &SubjectPhraseExpansion,
) -> bool {
    subject
        .groups
        .iter()
        .any(|group| directive.allowed_subject_groups.contains(group))
}

fn subject_index_permutations(total: usize, len: usize) -> Vec<Vec<usize>> {
    fn rec(
        total: usize,
        len: usize,
        current: &mut Vec<usize>,
        used: &mut HashSet<usize>,
        out: &mut Vec<Vec<usize>>,
    ) {
        if current.len() == len {
            out.push(current.clone());
            return;
        }

        for idx in 0..total {
            if used.contains(&idx) {
                continue;
            }
            used.insert(idx);
            current.push(idx);
            rec(total, len, current, used, out);
            current.pop();
            used.remove(&idx);
        }
    }

    let mut out = Vec::new();
    rec(total, len, &mut Vec::new(), &mut HashSet::new(), &mut out);
    out
}

fn subject_index_combinations(total: usize, len: usize) -> Vec<Vec<usize>> {
    fn rec(
        total: usize,
        len: usize,
        start: usize,
        current: &mut Vec<usize>,
        out: &mut Vec<Vec<usize>>,
    ) {
        if current.len() == len {
            out.push(current.clone());
            return;
        }

        for idx in start..total {
            current.push(idx);
            rec(total, len, idx + 1, current, out);
            current.pop();
        }
    }

    let mut out = Vec::new();
    rec(total, len, 0, &mut Vec::new(), &mut out);
    out
}

fn subject_index_orders(total: usize, len: usize) -> Vec<Vec<usize>> {
    if len <= 2 {
        subject_index_permutations(total, len)
    } else {
        subject_index_combinations(total, len)
    }
}

fn subject_phrase_combinations(
    selected: &[Vec<SubjectPhraseExpansion>],
) -> Vec<Vec<SubjectPhraseExpansion>> {
    let mut result: Vec<Vec<SubjectPhraseExpansion>> = vec![Vec::new()];
    for variants in selected {
        let mut next = Vec::new();
        for prefix in &result {
            for variant in variants {
                let mut combined = prefix.clone();
                combined.push(variant.clone());
                next.push(combined);
            }
        }
        result = next;
    }
    result
}

fn separator_options(subject_noise_words: &[String]) -> Vec<Vec<String>> {
    let mut options = vec![Vec::new()];
    options.extend(
        subject_noise_words
            .iter()
            .map(|word| phrase_words(word))
            .filter(|words| !words.is_empty()),
    );
    options
}

fn build_subject_directive_expansion(
    subjects: &[SubjectPhraseExpansion],
    directive: &DirectivePhraseExpansion,
    separators: &[Vec<String>],
) -> Vec<NodeExpansion> {
    let mut result: Vec<NodeExpansion> = vec![NodeExpansion {
        phrase_parts: subjects[0].phrase_parts.clone(),
        leaf_ids: Vec::new(),
        leaf_phrases: vec![subjects[0].phrase_parts.clone()],
        reject_subject_context_outside_span: true,
    }];

    for subject in subjects.iter().skip(1) {
        let mut next = Vec::new();
        for prefix in &result {
            for separator in separators {
                let mut expansion = prefix.clone();
                let mut leaf_phrase = Vec::new();
                expansion.phrase_parts.extend(separator.clone());
                leaf_phrase.extend(separator.clone());
                expansion.phrase_parts.extend(subject.phrase_parts.clone());
                leaf_phrase.extend(subject.phrase_parts.clone());
                expansion.leaf_phrases.push(leaf_phrase);
                next.push(expansion);
            }
        }
        result = next;
    }

    for expansion in &mut result {
        expansion
            .phrase_parts
            .extend(directive.phrase_parts.clone());
        expansion.leaf_phrases.push(directive.phrase_parts.clone());
        let mut emitted_any_subject_action = false;
        for subject in subjects {
            if subject.has_action {
                expansion.leaf_ids.push(subject.id.clone());
                expansion.leaf_ids.push(directive.id.clone());
                emitted_any_subject_action = true;
            }
        }
        if !emitted_any_subject_action {
            expansion.leaf_ids.push(directive.id.clone());
        }
    }

    result
}

fn expand_subject_directive(
    max_subjects: usize,
    subject_noise_words: &[String],
    subjects: &[SubjectDirectiveSubject],
    directives: &[SubjectDirectiveDirective],
) -> Vec<NodeExpansion> {
    let subject_variants: Vec<Vec<SubjectPhraseExpansion>> =
        subjects.iter().map(subject_phrase_expansions).collect();
    let directive_variants: Vec<DirectivePhraseExpansion> = directives
        .iter()
        .flat_map(directive_phrase_expansions)
        .collect();
    let separators = separator_options(subject_noise_words);
    let mut result = Vec::new();

    for subject_count in 1..=max_subjects.min(subject_variants.len()) {
        for indices in subject_index_orders(subject_variants.len(), subject_count) {
            let selected_variants: Vec<Vec<SubjectPhraseExpansion>> = indices
                .iter()
                .map(|idx| subject_variants[*idx].clone())
                .collect();
            if subject_count > 1
                && selected_variants
                    .iter()
                    .any(|variants| variants.first().is_some_and(|subject| !subject.can_combine))
            {
                continue;
            }
            for subject_combo in subject_phrase_combinations(&selected_variants) {
                for directive in &directive_variants {
                    if !subject_combo
                        .iter()
                        .all(|subject| directive_allows_subject(directive, subject))
                    {
                        continue;
                    }
                    result.extend(build_subject_directive_expansion(
                        &subject_combo,
                        directive,
                        &separators,
                    ));
                }
            }
        }
    }

    result
}

fn expand_node(node: &CommandNode) -> Vec<NodeExpansion> {
    match node {
        CommandNode::Leaf {
            id,
            phrase_variations,
            ..
        } => {
            let id = id.clone();
            phrase_variations
                .iter()
                .map(|phrase| {
                    let words: Vec<String> = phrase.split_whitespace().map(String::from).collect();
                    NodeExpansion {
                        phrase_parts: words.clone(),
                        leaf_ids: vec![id.clone()],
                        leaf_phrases: vec![words],
                        reject_subject_context_outside_span: false,
                    }
                })
                .collect()
        }
        CommandNode::OneOf { children, .. } => {
            let mut result = Vec::new();
            for child in children {
                result.extend(expand_node(child));
            }
            result
        }
        CommandNode::Sequence { children, .. } => {
            let children_expansions: Vec<Vec<NodeExpansion>> =
                children.iter().map(expand_node).collect();

            let mut result = Vec::new();
            let mut stacks: Vec<Vec<usize>> = vec![vec![]];
            for expansions in &children_expansions {
                let mut next = Vec::new();
                for prefix in &stacks {
                    for i in 0..expansions.len() {
                        let mut combined = prefix.clone();
                        combined.push(i);
                        next.push(combined);
                    }
                }
                stacks = next;
            }

            for indices in stacks {
                let mut phrases = Vec::new();
                let mut leaves = Vec::new();
                let mut leaf_phrases = Vec::new();
                let mut reject_subject_context_outside_span = false;
                for (child_idx, expansion_idx) in indices.iter().enumerate() {
                    let expansion = &children_expansions[child_idx][*expansion_idx];
                    phrases.extend(expansion.phrase_parts.clone());
                    leaves.extend(expansion.leaf_ids.clone());
                    leaf_phrases.extend(expansion.leaf_phrases.clone());
                    reject_subject_context_outside_span |=
                        expansion.reject_subject_context_outside_span;
                }
                result.push(NodeExpansion {
                    phrase_parts: phrases,
                    leaf_ids: leaves,
                    leaf_phrases,
                    reject_subject_context_outside_span,
                });
            }

            result
        }
        CommandNode::SubjectDirective {
            max_subjects,
            subject_noise_words,
            subjects,
            directives,
            ..
        } => expand_subject_directive(*max_subjects, subject_noise_words, subjects, directives),
    }
}

fn collect_subject_directive_context_tokens(node: &CommandNode, out: &mut HashSet<String>) {
    match node {
        CommandNode::Leaf { .. } => {}
        CommandNode::Sequence { children, .. } | CommandNode::OneOf { children, .. } => {
            for child in children {
                collect_subject_directive_context_tokens(child, out);
            }
        }
        CommandNode::SubjectDirective {
            subject_noise_words,
            subjects,
            ..
        } => {
            for phrase in subject_noise_words {
                out.extend(phrase_words(phrase));
            }
            for subject in subjects {
                for phrase in &subject.phrase_variations {
                    out.extend(phrase_words(phrase));
                }
            }
        }
    }
}

fn push_unique_slot_phrase(
    out: &mut Vec<SlotPhrase>,
    seen: &mut HashSet<String>,
    phrase: &str,
    encoder: &dyn PhoneticEncoder,
) {
    let words = phrase_words(phrase);
    let key = words.join("\u{1f}");
    if !seen.insert(key) {
        return;
    }

    if let Some(slot_phrase) = slot_phrase_from_words(words, encoder) {
        out.push(slot_phrase);
    }
}

fn collect_subject_directive_slot_phrases(
    node: &CommandNode,
    subject_slots: &mut Vec<SlotPhrase>,
    directive_slots: &mut Vec<SlotPhrase>,
    seen_subject_slots: &mut HashSet<String>,
    seen_directive_slots: &mut HashSet<String>,
    encoder: &dyn PhoneticEncoder,
) {
    match node {
        CommandNode::Leaf { .. } => {}
        CommandNode::Sequence { children, .. } | CommandNode::OneOf { children, .. } => {
            for child in children {
                collect_subject_directive_slot_phrases(
                    child,
                    subject_slots,
                    directive_slots,
                    seen_subject_slots,
                    seen_directive_slots,
                    encoder,
                );
            }
        }
        CommandNode::SubjectDirective {
            subjects,
            directives,
            ..
        } => {
            for subject in subjects {
                for phrase in &subject.phrase_variations {
                    push_unique_slot_phrase(subject_slots, seen_subject_slots, phrase, encoder);
                }
            }
            for directive in directives {
                for phrase in &directive.phrase_variations {
                    push_unique_slot_phrase(directive_slots, seen_directive_slots, phrase, encoder);
                }
            }
        }
    }
}

fn build_index(nodes: &[CommandNode], encoder: &dyn PhoneticEncoder) -> CommandIndex {
    let mut expanded_phrases = Vec::new();
    let mut expanded_by_word_count: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut subject_directive_context_tokens = HashSet::new();
    let mut subject_slot_phrases = Vec::new();
    let mut directive_slot_phrases = Vec::new();
    let mut seen_subject_slots = HashSet::new();
    let mut seen_directive_slots = HashSet::new();

    for node in nodes {
        collect_subject_directive_context_tokens(node, &mut subject_directive_context_tokens);
        collect_subject_directive_slot_phrases(
            node,
            &mut subject_slot_phrases,
            &mut directive_slot_phrases,
            &mut seen_subject_slots,
            &mut seen_directive_slots,
            encoder,
        );
        let expansions = expand_node(node);
        let (root_id, root_priority) = node_id_and_priority(node);
        for expansion in expansions {
            let phrase_parts = expansion.phrase_parts;
            let phrase = phrase_parts.join(" ");
            let phrase_no_spaces: String = phrase_parts.join("");
            let phoneme_key = encoder.encode(&phrase_no_spaces);
            let word_count = phrase_parts.len();
            let expanded_idx = expanded_phrases.len();
            expanded_by_word_count
                .entry(word_count)
                .or_default()
                .push(expanded_idx);
            expanded_phrases.push(ExpandedPhrase {
                phrase,
                phrase_no_spaces,
                phoneme_key,
                root_id: root_id.clone(),
                root_priority,
                leaf_ids: expansion.leaf_ids,
                leaf_phrases: expansion.leaf_phrases,
                word_count,
                reject_subject_context_outside_span: expansion.reject_subject_context_outside_span,
            });
        }
    }
    subject_directive_context_tokens.insert("все".to_string());

    add_exact_compound_alias(
        &mut expanded_phrases,
        &mut expanded_by_word_count,
        encoder,
        ExactCompoundAlias {
            phrase_parts: &["все", "за", "мной"],
            root_id: "order",
            leaf_ids: &["to_all_lance", "follow_me"],
            leaf_phrases: &[&["все"], &["за", "мной"]],
            root_priority: 0,
            reject_subject_context_outside_span: true,
        },
    );
    add_exact_compound_alias(
        &mut expanded_phrases,
        &mut expanded_by_word_count,
        encoder,
        ExactCompoundAlias {
            phrase_parts: &["все", "ко", "мне"],
            root_id: "order",
            leaf_ids: &["to_all_lance", "follow_me"],
            leaf_phrases: &[&["все"], &["ко", "мне"]],
            root_priority: 0,
            reject_subject_context_outside_span: true,
        },
    );

    let subject_directive_context_alias_tokens: HashSet<String> = STT_CONFUSION_PATTERNS
        .iter()
        .filter(|pattern| pattern.from.len() == 1 && pattern.to.len() == 1)
        .filter(|pattern| subject_directive_context_tokens.contains(pattern.to[0]))
        .map(|pattern| pattern.from[0].to_string())
        .collect();

    CommandIndex {
        expanded_phrases,
        expanded_by_word_count,
        subject_directive_context_tokens,
        subject_directive_context_alias_tokens,
        subject_slot_phrases,
        directive_slot_phrases,
    }
}

struct ExactCompoundAlias {
    phrase_parts: &'static [&'static str],
    root_id: &'static str,
    leaf_ids: &'static [&'static str],
    leaf_phrases: &'static [&'static [&'static str]],
    root_priority: u32,
    reject_subject_context_outside_span: bool,
}

fn add_exact_compound_alias(
    expanded_phrases: &mut Vec<ExpandedPhrase>,
    expanded_by_word_count: &mut HashMap<usize, Vec<usize>>,
    encoder: &dyn PhoneticEncoder,
    alias: ExactCompoundAlias,
) {
    if alias.leaf_ids.is_empty()
        || !alias.leaf_ids.iter().all(|leaf_id| {
            expanded_phrases
                .iter()
                .any(|phrase| phrase.leaf_ids.iter().any(|id| id == leaf_id))
        })
    {
        return;
    }

    let phrase_parts: Vec<String> = alias
        .phrase_parts
        .iter()
        .map(|part| (*part).to_string())
        .collect();
    let phrase = phrase_parts.join(" ");
    if expanded_phrases
        .iter()
        .any(|expanded| expanded.root_id == alias.root_id && expanded.phrase == phrase)
    {
        return;
    }

    let phrase_no_spaces = phrase_parts.join("");
    let word_count = phrase_parts.len();
    let expanded_idx = expanded_phrases.len();
    expanded_by_word_count
        .entry(word_count)
        .or_default()
        .push(expanded_idx);
    expanded_phrases.push(ExpandedPhrase {
        phrase,
        phrase_no_spaces: phrase_no_spaces.clone(),
        phoneme_key: encoder.encode(&phrase_no_spaces),
        root_id: alias.root_id.to_string(),
        root_priority: alias.root_priority,
        leaf_ids: alias
            .leaf_ids
            .iter()
            .map(|leaf_id| (*leaf_id).to_string())
            .collect(),
        leaf_phrases: alias
            .leaf_phrases
            .iter()
            .map(|phrase| phrase.iter().map(|part| (*part).to_string()).collect())
            .collect(),
        word_count,
        reject_subject_context_outside_span: alias.reject_subject_context_outside_span,
    });
}

pub struct PhoneticCommandAnalyzerV3 {
    command_nodes: Arc<RwLock<Vec<CommandNode>>>,
    cache: RwLock<IndexCache>,
    encoder: Box<dyn PhoneticEncoder>,
    max_ngram_length: usize,
    min_confidence: f32,
    early_gate_max_words: usize,
    top_n: usize,
    short_word_max_len: usize,
}

impl PhoneticCommandAnalyzerV3 {
    pub fn new(
        command_nodes: Arc<RwLock<Vec<CommandNode>>>,
        encoder: Box<dyn PhoneticEncoder>,
        max_ngram_length: usize,
        min_confidence: f32,
        early_gate_max_words: usize,
        top_n: usize,
        short_word_max_len: usize,
    ) -> Self {
        let snapshot = command_nodes.read().unwrap().clone();
        let fp = fingerprint_nodes(&snapshot);
        let index = build_index(&snapshot, &*encoder);

        tracing::info!(
            expanded = index.expanded_phrases.len(),
            "PhoneticCommandAnalyzerV3 initialized"
        );

        Self {
            command_nodes,
            cache: RwLock::new(IndexCache {
                fingerprint: fp,
                index,
            }),
            encoder,
            max_ngram_length: if max_ngram_length == 0 {
                DEFAULT_MAX_NGRAM
            } else {
                max_ngram_length
            },
            min_confidence,
            early_gate_max_words: if early_gate_max_words == 0 {
                DEFAULT_EARLY_GATE_MAX_WORDS
            } else {
                early_gate_max_words
            },
            top_n: if top_n == 0 { DEFAULT_TOP_N } else { top_n },
            short_word_max_len: if short_word_max_len == 0 {
                DEFAULT_SHORT_WORD_MAX_LEN
            } else {
                short_word_max_len
            },
        }
    }

    fn ensure_index_current(&self) {
        let snapshot = self.command_nodes.read().unwrap().clone();
        let fp = fingerprint_nodes(&snapshot);
        {
            let r = self.cache.read().unwrap();
            if r.fingerprint == fp {
                return;
            }
        }
        let mut w = self.cache.write().unwrap();
        if w.fingerprint == fp {
            return;
        }
        w.index = build_index(&snapshot, &*self.encoder);
        w.fingerprint = fp;
        tracing::info!(
            expanded = w.index.expanded_phrases.len(),
            "PhoneticCommandAnalyzerV3 index rebuilt after preset change"
        );
    }

    fn normalize_source_text(text: &str) -> String {
        text.to_lowercase()
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { ' ' })
            .collect::<String>()
    }

    fn tokenize(text: &str) -> Vec<String> {
        text.split_whitespace().map(String::from).collect()
    }

    fn significant_word_count(tokens: &[String], short_word_max_len: usize) -> usize {
        tokens
            .iter()
            .filter(|token| !is_stop_like_token(token, short_word_max_len))
            .count()
    }

    fn generate_ngrams(
        words: &[String],
        original_spans: &[(usize, usize)],
        max_n: usize,
    ) -> Vec<Ngram> {
        let num_words = words.len();
        let mut ngrams = Vec::new();
        for n in (1..=max_n.min(num_words)).rev() {
            for i in 0..=num_words - n {
                ngrams.push(Ngram {
                    tokens: words[i..i + n].to_vec(),
                    start_token: i,
                    end_token: i + n,
                    original_start: original_spans[i].0,
                    original_end: original_spans[i + n - 1].1,
                });
            }
        }
        ngrams
    }

    fn build_variation(
        segments: Vec<String>,
        encoder: &dyn PhoneticEncoder,
        original_start: usize,
        original_end: usize,
        confusion_count: usize,
    ) -> Variation {
        let text = segments.join(" ");
        let text_no_spaces = segments.join("");
        let phonemes = encoder.encode(&text_no_spaces);
        Variation {
            text,
            text_no_spaces,
            phonemes,
            segment_count: segments.len(),
            original_start,
            original_end,
            confusion_count,
        }
    }

    fn enumerate_segment_variants(
        tokens: &[String],
        short_word_max_len: usize,
        cursor: usize,
        remaining_segments: usize,
        current_segments: &mut Vec<String>,
        out: &mut Vec<(Vec<String>, usize)>,
    ) {
        if remaining_segments == 0 {
            out.push((current_segments.clone(), cursor));
            return;
        }
        if cursor >= tokens.len() {
            return;
        }

        let min_tokens_needed = remaining_segments;
        if tokens.len() - cursor < min_tokens_needed {
            return;
        }

        current_segments.push(tokens[cursor].clone());
        Self::enumerate_segment_variants(
            tokens,
            short_word_max_len,
            cursor + 1,
            remaining_segments - 1,
            current_segments,
            out,
        );
        current_segments.pop();

        if tokens[cursor].chars().count() > short_word_max_len {
            return;
        }

        let mut short_run_end = cursor;
        while short_run_end < tokens.len()
            && tokens[short_run_end].chars().count() <= short_word_max_len
        {
            short_run_end += 1;
        }
        let short_run_len = short_run_end - cursor;
        if short_run_len < 2 {
            return;
        }

        let max_capture_by_segments = tokens.len() - cursor - (remaining_segments - 1);
        let max_capture = short_run_len.min(max_capture_by_segments);
        let mut merged_char_count = tokens[cursor].chars().count();
        for capture_len in 2..=max_capture {
            merged_char_count += tokens[cursor + capture_len - 1].chars().count();
            if merged_char_count > DEFAULT_MAX_MERGED_CHARS {
                break;
            }
            let merged = tokens[cursor..cursor + capture_len].join("");
            current_segments.push(merged);
            Self::enumerate_segment_variants(
                tokens,
                short_word_max_len,
                cursor + capture_len,
                remaining_segments - 1,
                current_segments,
                out,
            );
            current_segments.pop();
        }
    }

    fn generate_variations_for_ngram(
        tokens: &[String],
        original_spans: &[(usize, usize)],
        ngram: &Ngram,
        short_word_max_len: usize,
        encoder: &dyn PhoneticEncoder,
        confusion_count: usize,
    ) -> Vec<Variation> {
        let target_segments = ngram.tokens.len();
        let mut raw_variants = Vec::new();
        let mut current_segments = Vec::with_capacity(target_segments);
        Self::enumerate_segment_variants(
            tokens,
            short_word_max_len,
            ngram.start_token,
            target_segments,
            &mut current_segments,
            &mut raw_variants,
        );

        let mut result = Vec::new();
        let mut seen = HashSet::new();
        for (segments, consumed_end) in raw_variants {
            if consumed_end < ngram.end_token {
                continue;
            }
            let key = format!("{}|{}", segments.join("|"), consumed_end);
            if !seen.insert(key) {
                continue;
            }
            let original_end = if consumed_end == ngram.end_token {
                ngram.original_end
            } else {
                original_spans[consumed_end - 1].1
            };
            let variation = Self::build_variation(
                segments,
                encoder,
                ngram.original_start,
                original_end,
                confusion_count,
            );
            result.push(variation);
        }

        result
    }

    fn apply_confusion_once(
        tokens: &[String],
        original_spans: &[(usize, usize)],
        base_confusion_count: usize,
    ) -> Vec<TokenHypothesis> {
        let mut variants = Vec::new();

        for start in 0..tokens.len() {
            for pattern in STT_CONFUSION_PATTERNS {
                let end = start + pattern.from.len();
                if end > tokens.len() {
                    continue;
                }

                if !tokens[start..end]
                    .iter()
                    .map(String::as_str)
                    .eq(pattern.from.iter().copied())
                {
                    continue;
                }

                let mut transformed_tokens =
                    Vec::with_capacity(tokens.len() - pattern.from.len() + pattern.to.len());
                let mut transformed_spans = Vec::with_capacity(transformed_tokens.capacity());

                transformed_tokens.extend(tokens[..start].iter().cloned());
                transformed_spans.extend(original_spans[..start].iter().copied());

                let replacement_span = (original_spans[start].0, original_spans[end - 1].1);
                transformed_tokens.extend(pattern.to.iter().map(|token| (*token).to_string()));
                transformed_spans.extend(std::iter::repeat_n(replacement_span, pattern.to.len()));

                transformed_tokens.extend(tokens[end..].iter().cloned());
                transformed_spans.extend(original_spans[end..].iter().copied());

                variants.push(TokenHypothesis {
                    tokens: transformed_tokens,
                    spans: transformed_spans,
                    confusion_count: base_confusion_count + 1,
                });
            }
        }

        variants
    }

    fn slot_phrase_similarity(
        tokens: &[String],
        slot: &SlotPhrase,
        encoder: &dyn PhoneticEncoder,
    ) -> f32 {
        if tokens.is_empty() || tokens.len() != slot.tokens.len() {
            return 0.0;
        }

        let text_no_spaces = tokens.join("");
        let text_sim = levenshtein_similarity(&text_no_spaces, &slot.text_no_spaces);
        let phoneme_sim = levenshtein_similarity(&encoder.encode(&text_no_spaces), &slot.phonemes);
        text_sim.max(phoneme_sim)
    }

    fn has_directive_slot_context(
        index: &CommandIndex,
        tokens: &[String],
        replacement_start: usize,
        replacement_end: usize,
        encoder: &dyn PhoneticEncoder,
    ) -> bool {
        index.directive_slot_phrases.iter().any(|directive| {
            let directive_len = directive.tokens.len();
            if directive_len == 0 || directive_len > tokens.len() {
                return false;
            }

            (0..=tokens.len() - directive_len).any(|start| {
                let end = start + directive_len;
                if start < replacement_end && replacement_start < end {
                    return false;
                }

                let similarity =
                    Self::slot_phrase_similarity(&tokens[start..end], directive, encoder);
                similarity >= SLOT_DIRECTIVE_CONTEXT_MIN_SIMILARITY
            })
        })
    }

    fn has_any_directive_slot_context(
        index: &CommandIndex,
        tokens: &[String],
        encoder: &dyn PhoneticEncoder,
    ) -> bool {
        index.directive_slot_phrases.iter().any(|directive| {
            let directive_len = directive.tokens.len();
            if directive_len == 0 || directive_len > tokens.len() {
                return false;
            }

            (0..=tokens.len() - directive_len).any(|start| {
                let end = start + directive_len;
                let similarity =
                    Self::slot_phrase_similarity(&tokens[start..end], directive, encoder);
                similarity >= SLOT_DIRECTIVE_CONTEXT_MIN_SIMILARITY
            })
        })
    }

    fn has_any_loose_directive_slot_context(
        index: &CommandIndex,
        tokens: &[String],
        encoder: &dyn PhoneticEncoder,
    ) -> bool {
        index.directive_slot_phrases.iter().any(|directive| {
            let directive_len = directive.tokens.len();
            if directive_len == 0 || directive_len > tokens.len() {
                return false;
            }

            (0..=tokens.len() - directive_len).any(|start| {
                let end = start + directive_len;
                let similarity =
                    Self::slot_phrase_similarity(&tokens[start..end], directive, encoder);
                similarity >= SLOT_DIRECTIVE_NOISE_DROP_MIN_SIMILARITY
            })
        })
    }

    fn is_known_subject_context_token(index: &CommandIndex, token: &str) -> bool {
        index.subject_directive_context_tokens.contains(token)
            || index.subject_directive_context_alias_tokens.contains(token)
    }

    fn has_subject_slot_context(
        index: &CommandIndex,
        tokens: &[String],
        encoder: &dyn PhoneticEncoder,
    ) -> bool {
        tokens.iter().enumerate().any(|(idx, token)| {
            if Self::is_known_subject_context_token(index, token) {
                return true;
            }

            Self::best_subject_slot_replacement(index, &tokens[idx..idx + 1], encoder).is_some()
        })
    }

    fn best_subject_slot_replacement<'a>(
        index: &'a CommandIndex,
        tokens: &[String],
        encoder: &dyn PhoneticEncoder,
    ) -> Option<(&'a SlotPhrase, f32)> {
        let mut best: Option<(&SlotPhrase, f32)> = None;
        let mut runner_up = 0.0_f32;

        for subject in &index.subject_slot_phrases {
            if subject.tokens.len() != tokens.len()
                || subject.tokens.len() != 1
                || subject.tokens == tokens
            {
                continue;
            }

            let input_chars = tokens[0].chars().count();
            let subject_chars = subject.tokens[0].chars().count();
            let is_short_input = (SLOT_SUBJECT_SHORT_MIN_TOKEN_CHARS
                ..=SLOT_SUBJECT_SHORT_MAX_TOKEN_CHARS)
                .contains(&input_chars);
            if !is_short_input && input_chars < SLOT_SUBJECT_MIN_TOKEN_CHARS {
                continue;
            }
            if subject_chars < SLOT_SUBJECT_MIN_TOKEN_CHARS
                || input_chars.abs_diff(subject_chars) > 2
            {
                continue;
            }

            let text_no_spaces = tokens.join("");
            let text_sim = levenshtein_similarity(&text_no_spaces, &subject.text_no_spaces);
            let phoneme_sim =
                levenshtein_similarity(&encoder.encode(&text_no_spaces), &subject.phonemes);
            let min_component_similarity = if is_short_input {
                SLOT_SUBJECT_SHORT_MIN_COMPONENT_SIMILARITY
            } else {
                SLOT_SUBJECT_MIN_COMPONENT_SIMILARITY
            };
            if text_sim < min_component_similarity || phoneme_sim < min_component_similarity {
                continue;
            }

            let similarity = text_sim.max(phoneme_sim);
            match best {
                Some((_, best_similarity)) if similarity > best_similarity => {
                    runner_up = best_similarity;
                    best = Some((subject, similarity));
                }
                Some(_) => {
                    runner_up = runner_up.max(similarity);
                }
                None => {
                    best = Some((subject, similarity));
                }
            }
        }

        let (subject, similarity) = best?;
        let is_short_input = tokens[0].chars().count() <= SLOT_SUBJECT_SHORT_MAX_TOKEN_CHARS;
        let min_similarity = if is_short_input {
            SLOT_SUBJECT_SHORT_MIN_SIMILARITY
        } else {
            SLOT_SUBJECT_MIN_SIMILARITY
        };
        if similarity < min_similarity {
            return None;
        }
        let min_margin = if is_short_input {
            SLOT_SUBJECT_SHORT_MIN_MARGIN
        } else {
            SLOT_SUBJECT_MIN_MARGIN
        };
        if similarity - runner_up < min_margin {
            return None;
        }

        Some((subject, similarity))
    }

    fn apply_slot_fuzzy_once(
        index: &CommandIndex,
        tokens: &[String],
        spans: &[(usize, usize)],
        encoder: &dyn PhoneticEncoder,
        base_confusion_count: usize,
        allow_loose_directive_context: bool,
    ) -> Vec<TokenHypothesis> {
        let mut variants = Vec::new();
        let has_directive_context = if allow_loose_directive_context {
            Self::has_any_loose_directive_slot_context(index, tokens, encoder)
        } else {
            Self::has_any_directive_slot_context(index, tokens, encoder)
        };
        if !has_directive_context {
            return variants;
        }

        for start in 0..tokens.len() {
            if Self::is_known_subject_context_token(index, &tokens[start]) {
                continue;
            }

            for pattern in SLOT_SUBJECT_CONFUSION_PATTERNS {
                let end = start + pattern.from.len();
                if end > tokens.len() {
                    continue;
                }
                if !tokens[start..end]
                    .iter()
                    .map(String::as_str)
                    .eq(pattern.from.iter().copied())
                {
                    continue;
                }
                let has_context = if allow_loose_directive_context {
                    Self::has_any_loose_directive_slot_context(index, tokens, encoder)
                } else {
                    Self::has_directive_slot_context(index, tokens, start, end, encoder)
                };
                if !has_context {
                    continue;
                }

                let mut transformed_tokens =
                    Vec::with_capacity(tokens.len() - pattern.from.len() + pattern.to.len());
                let mut transformed_spans = Vec::with_capacity(transformed_tokens.capacity());

                transformed_tokens.extend(tokens[..start].iter().cloned());
                transformed_spans.extend(spans[..start].iter().copied());

                let replacement_span = (spans[start].0, spans[end - 1].1);
                transformed_tokens.extend(pattern.to.iter().map(|token| (*token).to_string()));
                transformed_spans.extend(std::iter::repeat_n(replacement_span, pattern.to.len()));

                transformed_tokens.extend(tokens[end..].iter().cloned());
                transformed_spans.extend(spans[end..].iter().copied());

                variants.push(TokenHypothesis {
                    tokens: transformed_tokens,
                    spans: transformed_spans,
                    confusion_count: base_confusion_count + 1,
                });
            }

            let end = start + 1;
            let Some((subject, _similarity)) =
                Self::best_subject_slot_replacement(index, &tokens[start..end], encoder)
            else {
                continue;
            };
            if subject.tokens.len() != 1 {
                continue;
            }

            let has_context = if allow_loose_directive_context {
                Self::has_any_loose_directive_slot_context(index, tokens, encoder)
            } else {
                Self::has_directive_slot_context(index, tokens, start, end, encoder)
            };
            if !has_context {
                continue;
            }

            let mut transformed_tokens = Vec::with_capacity(tokens.len());
            let mut transformed_spans = Vec::with_capacity(tokens.len());

            transformed_tokens.extend(tokens[..start].iter().cloned());
            transformed_spans.extend(spans[..start].iter().copied());

            transformed_tokens.extend(subject.tokens.iter().cloned());
            transformed_spans.push((spans[start].0, spans[start].1));

            transformed_tokens.extend(tokens[end..].iter().cloned());
            transformed_spans.extend(spans[end..].iter().copied());

            variants.push(TokenHypothesis {
                tokens: transformed_tokens,
                spans: transformed_spans,
                confusion_count: base_confusion_count + 1,
            });
        }

        variants
    }

    fn apply_internal_noise_drop_once(
        index: &CommandIndex,
        tokens: &[String],
        spans: &[(usize, usize)],
        encoder: &dyn PhoneticEncoder,
        base_confusion_count: usize,
    ) -> Vec<TokenHypothesis> {
        if tokens.len() < 3 || tokens.len() > INTERNAL_NOISE_DROP_MAX_TOKENS {
            return Vec::new();
        }

        let mut variants = Vec::new();
        for drop_idx in 1..tokens.len() - 1 {
            if !is_stop_like_token(&tokens[drop_idx], DEFAULT_SHORT_WORD_MAX_LEN) {
                continue;
            }
            if Self::is_known_subject_context_token(index, &tokens[drop_idx - 1])
                && Self::is_known_subject_context_token(index, &tokens[drop_idx + 1])
            {
                continue;
            }

            let mut transformed_tokens = Vec::with_capacity(tokens.len() - 1);
            let mut transformed_spans = Vec::with_capacity(spans.len() - 1);
            transformed_tokens.extend(tokens[..drop_idx].iter().cloned());
            transformed_spans.extend(spans[..drop_idx].iter().copied());
            transformed_tokens.extend(tokens[drop_idx + 1..].iter().cloned());
            transformed_spans.extend(spans[drop_idx + 1..].iter().copied());

            if !Self::has_any_loose_directive_slot_context(index, &transformed_tokens, encoder)
                || !Self::has_subject_slot_context(index, &transformed_tokens, encoder)
            {
                continue;
            }

            variants.push(TokenHypothesis {
                tokens: transformed_tokens,
                spans: transformed_spans,
                confusion_count: base_confusion_count + 1,
            });
        }

        variants
    }

    fn generate_token_normalization_variants(
        index: &CommandIndex,
        tokens: &[String],
        original_spans: &[(usize, usize)],
        encoder: &dyn PhoneticEncoder,
    ) -> Vec<TokenHypothesis> {
        fn push_unique(
            variants: &mut Vec<TokenHypothesis>,
            seen: &mut HashSet<String>,
            hypothesis: TokenHypothesis,
        ) -> Option<TokenHypothesis> {
            let key = hypothesis.tokens.join("\u{1f}");
            if !seen.insert(key) {
                return None;
            }
            variants.push(hypothesis.clone());
            Some(hypothesis)
        }

        let mut variants = Vec::new();
        let mut seen = HashSet::new();

        for first in Self::apply_confusion_once(tokens, original_spans, 0) {
            let Some(first) = push_unique(&mut variants, &mut seen, first) else {
                continue;
            };

            for second in
                Self::apply_confusion_once(&first.tokens, &first.spans, first.confusion_count)
            {
                push_unique(&mut variants, &mut seen, second);
            }

            for slot in Self::apply_slot_fuzzy_once(
                index,
                &first.tokens,
                &first.spans,
                encoder,
                first.confusion_count,
                false,
            ) {
                push_unique(&mut variants, &mut seen, slot);
            }
        }

        for slot in Self::apply_slot_fuzzy_once(index, tokens, original_spans, encoder, 0, false) {
            push_unique(&mut variants, &mut seen, slot);
        }

        for noise_drop in
            Self::apply_internal_noise_drop_once(index, tokens, original_spans, encoder, 0)
        {
            let Some(noise_drop) = push_unique(&mut variants, &mut seen, noise_drop) else {
                continue;
            };

            for slot in Self::apply_slot_fuzzy_once(
                index,
                &noise_drop.tokens,
                &noise_drop.spans,
                encoder,
                noise_drop.confusion_count,
                true,
            ) {
                push_unique(&mut variants, &mut seen, slot);
            }
        }

        variants
    }

    fn generate_input_variations(
        index: &CommandIndex,
        tokens: &[String],
        original_spans: &[(usize, usize)],
        max_n: usize,
        short_word_max_len: usize,
        encoder: &dyn PhoneticEncoder,
    ) -> Vec<Variation> {
        let ngrams = Self::generate_ngrams(tokens, original_spans, max_n);
        let mut variations = Vec::new();
        for ngram in &ngrams {
            variations.extend(Self::generate_variations_for_ngram(
                tokens,
                original_spans,
                ngram,
                short_word_max_len,
                encoder,
                0,
            ));
        }

        let token_hypotheses =
            Self::generate_token_normalization_variants(index, tokens, original_spans, encoder);

        let mut seen_hypotheses = HashSet::new();
        for hypothesis in token_hypotheses {
            let hypothesis_key = hypothesis.tokens.join("\u{1f}");
            if !seen_hypotheses.insert(hypothesis_key) {
                continue;
            }
            let ngrams = Self::generate_ngrams(&hypothesis.tokens, &hypothesis.spans, max_n);
            for ngram in &ngrams {
                variations.extend(Self::generate_variations_for_ngram(
                    &hypothesis.tokens,
                    &hypothesis.spans,
                    ngram,
                    short_word_max_len,
                    encoder,
                    hypothesis.confusion_count,
                ));
            }
        }
        variations
    }

    fn retrieve_top_candidates(
        index: &CommandIndex,
        variation_phonemes: &str,
        variation_word_count: usize,
        top_n: usize,
    ) -> Vec<RetrievedCandidate> {
        fn retrieved_is_better(
            index: &CommandIndex,
            left: &RetrievedCandidate,
            right: &RetrievedCandidate,
        ) -> bool {
            let left_expanded = &index.expanded_phrases[left.expanded_idx];
            let right_expanded = &index.expanded_phrases[right.expanded_idx];
            left.phoneme_similarity
                .partial_cmp(&right.phoneme_similarity)
                .unwrap_or(Ordering::Equal)
                .then_with(|| {
                    left_expanded
                        .root_priority
                        .cmp(&right_expanded.root_priority)
                })
                .then_with(|| left_expanded.word_count.cmp(&right_expanded.word_count))
                .then_with(|| left_expanded.phrase.len().cmp(&right_expanded.phrase.len()))
                == Ordering::Greater
        }

        let limit = top_n.max(1);
        let mut scored = Vec::with_capacity(limit);
        let min_word_count = variation_word_count.saturating_sub(1);
        let max_word_count = variation_word_count + 1;

        for word_count in min_word_count..=max_word_count {
            let Some(expanded_indices) = index.expanded_by_word_count.get(&word_count) else {
                continue;
            };
            for &expanded_idx in expanded_indices {
                let expanded = &index.expanded_phrases[expanded_idx];
                let candidate = RetrievedCandidate {
                    expanded_idx,
                    phoneme_similarity: levenshtein_similarity(
                        variation_phonemes,
                        &expanded.phoneme_key,
                    ),
                };
                let insert_at = scored
                    .iter()
                    .position(|current| retrieved_is_better(index, &candidate, current))
                    .unwrap_or(scored.len());
                if insert_at >= limit {
                    continue;
                }
                scored.insert(insert_at, candidate);
                if scored.len() > limit {
                    scored.pop();
                }
            }
        }

        scored
    }

    fn leaf_segment_similarity(
        input_tokens: &[&str],
        leaf_phrase: &[String],
        encoder: &dyn PhoneticEncoder,
    ) -> f32 {
        if input_tokens.is_empty() || leaf_phrase.is_empty() {
            return 0.0;
        }

        let input_phrase = input_tokens.join(" ");
        let leaf_phrase = leaf_phrase.join(" ");
        let text_sim = levenshtein_similarity(&input_phrase, &leaf_phrase);
        let phoneme_sim = levenshtein_similarity(
            &encoder.encode(&input_phrase),
            &encoder.encode(&leaf_phrase),
        );
        text_sim.max(phoneme_sim)
    }

    fn leaf_segment_completeness(input_len: usize, leaf_len: usize) -> f32 {
        if input_len == 0 || leaf_len == 0 {
            return 0.0;
        }

        (input_len.min(leaf_len) as f32 / leaf_len.max(1) as f32).clamp(0.0, 1.0)
    }

    fn leaf_partition_score(
        leaf_idx: usize,
        token_idx: usize,
        input_tokens: &[&str],
        leaf_phrases: &[Vec<String>],
        encoder: &dyn PhoneticEncoder,
        memo: &mut HashMap<(usize, usize), Option<LeafPartitionScore>>,
    ) -> Option<LeafPartitionScore> {
        if leaf_idx == leaf_phrases.len() {
            return (token_idx == input_tokens.len()).then_some(LeafPartitionScore {
                similarity_sum: 0.0,
                min_similarity: 1.0,
                completeness_sum: 0.0,
            });
        }

        if let Some(cached) = memo.get(&(leaf_idx, token_idx)) {
            return *cached;
        }

        let leaves_after = leaf_phrases.len() - leaf_idx - 1;
        if input_tokens.len().saturating_sub(token_idx) < leaves_after + 1 {
            memo.insert((leaf_idx, token_idx), None);
            return None;
        }

        let leaf_len = leaf_phrases[leaf_idx].len().max(1);
        let remaining_limit = input_tokens.len() - token_idx - leaves_after;
        let max_segment_len = remaining_limit.min(leaf_len + 2);
        let mut best: Option<LeafPartitionScore> = None;

        for segment_len in 1..=max_segment_len {
            let segment_end = token_idx + segment_len;
            let segment_similarity = Self::leaf_segment_similarity(
                &input_tokens[token_idx..segment_end],
                &leaf_phrases[leaf_idx],
                encoder,
            );
            let segment_completeness = Self::leaf_segment_completeness(segment_len, leaf_len);

            let Some(rest) = Self::leaf_partition_score(
                leaf_idx + 1,
                segment_end,
                input_tokens,
                leaf_phrases,
                encoder,
                memo,
            ) else {
                continue;
            };

            let candidate = LeafPartitionScore {
                similarity_sum: segment_similarity + rest.similarity_sum,
                min_similarity: segment_similarity.min(rest.min_similarity),
                completeness_sum: segment_completeness + rest.completeness_sum,
            };

            if best.is_none_or(|current| candidate.similarity_sum > current.similarity_sum) {
                best = Some(candidate);
            }
        }

        memo.insert((leaf_idx, token_idx), best);
        best
    }

    fn compound_leaf_support(
        variation: &Variation,
        expanded: &ExpandedPhrase,
        encoder: &dyn PhoneticEncoder,
    ) -> LeafSupport {
        if expanded.leaf_phrases.len() <= 1 {
            return LeafSupport {
                average_similarity: 1.0,
                min_similarity: 1.0,
                average_completeness: 1.0,
            };
        }

        let input_tokens: Vec<&str> = variation.text.split_whitespace().collect();
        if input_tokens.is_empty() || expanded.leaf_phrases.is_empty() {
            return LeafSupport {
                average_similarity: 0.0,
                min_similarity: 0.0,
                average_completeness: 0.0,
            };
        }

        let mut memo = HashMap::new();
        let Some(partition_score) = Self::leaf_partition_score(
            0,
            0,
            &input_tokens,
            &expanded.leaf_phrases,
            encoder,
            &mut memo,
        ) else {
            return LeafSupport {
                average_similarity: 0.0,
                min_similarity: 0.0,
                average_completeness: 0.0,
            };
        };

        let leaf_count = expanded.leaf_phrases.len() as f32;
        LeafSupport {
            average_similarity: (partition_score.similarity_sum / leaf_count).clamp(0.0, 1.0),
            min_similarity: partition_score.min_similarity.clamp(0.0, 1.0),
            average_completeness: (partition_score.completeness_sum / leaf_count).clamp(0.0, 1.0),
        }
    }

    fn score_candidate(
        variation: &Variation,
        expanded: &ExpandedPhrase,
        phoneme_sim: f32,
        encoder: &dyn PhoneticEncoder,
    ) -> ScoreBreakdown {
        let text_sim =
            levenshtein_similarity(&variation.text_no_spaces, &expanded.phrase_no_spaces);
        let var_words = variation.segment_count.max(1);
        let cmd_words = expanded.word_count.max(1);
        let max_words = var_words.max(cmd_words) as f32;
        let len_gap = var_words.abs_diff(cmd_words) as f32;
        let len_sim = (1.0 - len_gap / max_words).clamp(0.0, 1.0);
        let leaf_support = Self::compound_leaf_support(variation, expanded, encoder);
        let has_structural_parts = expanded.leaf_phrases.len() > 1;

        let mut final_score = if has_structural_parts {
            let structural_support =
                0.70 * leaf_support.average_similarity + 0.30 * leaf_support.average_completeness;
            0.50 * phoneme_sim + 0.20 * text_sim + 0.10 * len_sim + 0.20 * structural_support
        } else {
            0.60 * phoneme_sim + 0.30 * text_sim + 0.10 * len_sim
        }
        .clamp(0.0, 1.0);
        let confusion_penalty = variation.confusion_count as f32 * 0.02;
        final_score = (final_score - confusion_penalty).clamp(0.0, 1.0);
        if has_structural_parts && leaf_support.min_similarity <= 0.60 {
            final_score = final_score.min(0.69);
        }
        if expanded.leaf_ids.len() == 1
            && expanded.reject_subject_context_outside_span
            && variation.segment_count <= SHORT_SUBJECT_DIRECTIVE_MAX_WORDS
            && (text_sim < SHORT_SUBJECT_DIRECTIVE_MIN_TEXT_SIMILARITY
                || phoneme_sim < SHORT_SUBJECT_DIRECTIVE_MIN_PHONEME_SIMILARITY)
        {
            final_score = final_score.min(0.69);
        }
        if variation.text.split_whitespace().next() == Some("все")
            && expanded
                .leaf_ids
                .iter()
                .any(|leaf_id| leaf_id == "to_all_lance")
        {
            if expanded.phrase == "все за мной" || expanded.phrase == "все ко мне"
            {
                if variation.text != expanded.phrase {
                    final_score = final_score.min(0.69);
                }
            } else {
                final_score = final_score.min(0.69);
            }
        }

        ScoreBreakdown {
            final_score,
            phoneme_similarity: phoneme_sim,
            text_similarity: text_sim,
            length_similarity: len_sim,
            leaf_similarity: leaf_support.average_similarity,
            leaf_min_similarity: leaf_support.min_similarity,
            leaf_completeness: leaf_support.average_completeness,
            confusion_penalty,
        }
    }

    fn is_better_candidate(
        index: &CommandIndex,
        left: &ScoredCandidate,
        right: &ScoredCandidate,
    ) -> bool {
        if Self::clean_subspan_should_prefer(left, right) {
            return true;
        }
        if Self::clean_subspan_should_prefer(right, left) {
            return false;
        }

        let left_expanded = &index.expanded_phrases[left.expanded_idx];
        let right_expanded = &index.expanded_phrases[right.expanded_idx];
        left.score
            .final_score
            .partial_cmp(&right.score.final_score)
            .unwrap_or(Ordering::Equal)
            .then_with(|| {
                left_expanded
                    .root_priority
                    .cmp(&right_expanded.root_priority)
            })
            .then_with(|| left_expanded.word_count.cmp(&right_expanded.word_count))
            .then_with(|| left_expanded.phrase.len().cmp(&right_expanded.phrase.len()))
            == Ordering::Greater
    }

    fn clean_subspan_should_prefer(inner: &ScoredCandidate, envelope: &ScoredCandidate) -> bool {
        let inner_is_strict_subspan = envelope.original_start <= inner.original_start
            && inner.original_end <= envelope.original_end
            && (envelope.original_start < inner.original_start
                || inner.original_end < envelope.original_end);
        if !inner_is_strict_subspan {
            return false;
        }

        Self::is_clean_span_match(&inner.score) && !Self::is_clean_span_match(&envelope.score)
    }

    fn is_clean_span_match(score: &ScoreBreakdown) -> bool {
        score.final_score >= CLEAN_SUBSPAN_MIN_FINAL_SCORE
            && score.phoneme_similarity >= CLEAN_SUBSPAN_MIN_SIMILARITY
            && score.text_similarity >= CLEAN_SUBSPAN_MIN_SIMILARITY
            && score.leaf_min_similarity >= CLEAN_SUBSPAN_MIN_SIMILARITY
    }

    fn find_best_candidate(
        index: &CommandIndex,
        variations: &[Variation],
        top_n: usize,
        encoder: &dyn PhoneticEncoder,
        tokens: &[String],
    ) -> Option<ScoredCandidate> {
        let mut best: Option<ScoredCandidate> = None;

        for variation in variations {
            let retrieved = Self::retrieve_top_candidates(
                index,
                &variation.phonemes,
                variation.segment_count,
                top_n,
            );
            for candidate in retrieved {
                let expanded = &index.expanded_phrases[candidate.expanded_idx];
                let score = Self::score_candidate(
                    variation,
                    expanded,
                    candidate.phoneme_similarity,
                    encoder,
                );
                let scored = ScoredCandidate {
                    expanded_idx: candidate.expanded_idx,
                    score,
                    original_start: variation.original_start,
                    original_end: variation.original_end,
                    variation_text: variation.text.clone(),
                };
                if Self::has_subject_context_outside_span(index, &scored, tokens) {
                    continue;
                }

                match &best {
                    Some(current) => {
                        if Self::is_better_candidate(index, &scored, current) {
                            best = Some(scored);
                        }
                    }
                    None => best = Some(scored),
                }
            }
        }

        best
    }

    fn has_subject_context_outside_span(
        index: &CommandIndex,
        best: &ScoredCandidate,
        tokens: &[String],
    ) -> bool {
        let expanded = &index.expanded_phrases[best.expanded_idx];
        if !expanded.reject_subject_context_outside_span
            || index.subject_directive_context_tokens.is_empty()
        {
            return false;
        }

        let start = best.original_start.min(tokens.len());
        let end = best.original_end.min(tokens.len());
        if start == 0 && end >= tokens.len() {
            return false;
        }

        let mut has_outside_context = false;
        let mut outside_context_is_boundary_noise = true;

        for token in tokens[..start].iter().chain(tokens[end..].iter()) {
            if !index.subject_directive_context_tokens.contains(token)
                && !index.subject_directive_context_alias_tokens.contains(token)
            {
                continue;
            }

            has_outside_context = true;
            outside_context_is_boundary_noise &=
                is_stop_like_token(token, DEFAULT_SHORT_WORD_MAX_LEN);
        }

        if !has_outside_context {
            return false;
        }

        !(Self::is_clean_span_match(&best.score) && outside_context_is_boundary_noise)
    }

    fn to_output(index: &CommandIndex, best: Option<ScoredCandidate>) -> AnalyzeOutput {
        let Some(best) = best else {
            return AnalyzeOutput {
                flat: Vec::new(),
                compound: Vec::new(),
            };
        };

        let expanded = &index.expanded_phrases[best.expanded_idx];
        let confidence = best.score.final_score.clamp(0.0, 1.0);

        if expanded.leaf_ids.len() > 1 {
            let leaves: Vec<RecognizedCommand> = expanded
                .leaf_ids
                .iter()
                .filter_map(|leaf_id| {
                    RecognizedCommand::new_with_word_span(
                        leaf_id,
                        confidence,
                        &expanded.phrase,
                        Some((best.original_start, best.original_end)),
                    )
                    .ok()
                })
                .collect();

            let matched_words: Vec<String> = expanded
                .phrase
                .split_whitespace()
                .map(String::from)
                .collect();

            let compound = CompoundRecognizedCommand::new(
                &expanded.root_id,
                leaves,
                confidence,
                matched_words,
                (best.original_start, best.original_end),
            )
            .ok()
            .into_iter()
            .collect();

            return AnalyzeOutput {
                flat: Vec::new(),
                compound,
            };
        }

        let flat = RecognizedCommand::new_with_word_span(
            &expanded.leaf_ids[0],
            confidence,
            &expanded.phrase,
            Some((best.original_start, best.original_end)),
        )
        .ok()
        .into_iter()
        .collect();

        AnalyzeOutput {
            flat,
            compound: Vec::new(),
        }
    }

    fn log_diagnostics(
        index: &CommandIndex,
        variations: &[Variation],
        top_n: usize,
        encoder: &dyn PhoneticEncoder,
    ) {
        let mut scored = Vec::new();

        for variation in variations {
            for candidate in Self::retrieve_top_candidates(
                index,
                &variation.phonemes,
                variation.segment_count,
                top_n,
            ) {
                let expanded = &index.expanded_phrases[candidate.expanded_idx];
                let score = Self::score_candidate(
                    variation,
                    expanded,
                    candidate.phoneme_similarity,
                    encoder,
                );
                scored.push(ScoredCandidate {
                    expanded_idx: candidate.expanded_idx,
                    score,
                    original_start: variation.original_start,
                    original_end: variation.original_end,
                    variation_text: variation.text.clone(),
                });
            }
        }

        scored.sort_by(|a, b| {
            b.score
                .final_score
                .partial_cmp(&a.score.final_score)
                .unwrap_or(Ordering::Equal)
        });

        for candidate in scored.into_iter().take(12) {
            let expanded = &index.expanded_phrases[candidate.expanded_idx];
            tracing::info!(
                root = %expanded.root_id,
                leaves = ?expanded.leaf_ids,
                phrase = %expanded.phrase,
                variation = %candidate.variation_text,
                final_score = candidate.score.final_score,
                phoneme_similarity = candidate.score.phoneme_similarity,
                text_similarity = candidate.score.text_similarity,
                length_similarity = candidate.score.length_similarity,
                leaf_similarity = candidate.score.leaf_similarity,
                leaf_min_similarity = candidate.score.leaf_min_similarity,
                leaf_completeness = candidate.score.leaf_completeness,
                confusion_penalty = candidate.score.confusion_penalty,
                span_start = candidate.original_start,
                span_end = candidate.original_end,
                "analyzer v3 candidate"
            );
            eprintln!(
                "analyzer v3 candidate: root={} leaves={:?} phrase={:?} variation={:?} score={:.3} phoneme={:.3} text={:.3} len={:.3} leaf={:.3} leaf_min={:.3} leaf_complete={:.3} confusion_penalty={:.3} span={}..{}",
                expanded.root_id,
                expanded.leaf_ids,
                expanded.phrase,
                candidate.variation_text,
                candidate.score.final_score,
                candidate.score.phoneme_similarity,
                candidate.score.text_similarity,
                candidate.score.length_similarity,
                candidate.score.leaf_similarity,
                candidate.score.leaf_min_similarity,
                candidate.score.leaf_completeness,
                candidate.score.confusion_penalty,
                candidate.original_start,
                candidate.original_end,
            );
        }
    }

    fn analyze_inner(&self, words: &[String]) -> AnalyzeOutput {
        self.ensure_index_current();
        let cache = self.cache.read().unwrap();
        let index = &cache.index;

        if words.is_empty() {
            return AnalyzeOutput {
                flat: Vec::new(),
                compound: Vec::new(),
            };
        }

        let source_text = words.join(" ");
        let normalized_text = Self::normalize_source_text(&source_text);
        let tokens = Self::tokenize(&normalized_text);
        if tokens.is_empty() {
            return AnalyzeOutput {
                flat: Vec::new(),
                compound: Vec::new(),
            };
        }
        let significant = Self::significant_word_count(&tokens, self.short_word_max_len);
        if tokens.len() == 1 && significant == 0 {
            return AnalyzeOutput {
                flat: Vec::new(),
                compound: Vec::new(),
            };
        }
        if significant > self.early_gate_max_words {
            return AnalyzeOutput {
                flat: Vec::new(),
                compound: Vec::new(),
            };
        }

        let original_spans: Vec<(usize, usize)> =
            (0..tokens.len()).map(|idx| (idx, idx + 1)).collect();
        let variations = Self::generate_input_variations(
            index,
            &tokens,
            &original_spans,
            self.max_ngram_length,
            self.short_word_max_len,
            &*self.encoder,
        );
        if variations.is_empty() {
            return AnalyzeOutput {
                flat: Vec::new(),
                compound: Vec::new(),
            };
        }

        let best =
            Self::find_best_candidate(index, &variations, self.top_n, &*self.encoder, &tokens);
        let Some(best) = best else {
            return AnalyzeOutput {
                flat: Vec::new(),
                compound: Vec::new(),
            };
        };

        if std::env::var("MECH_COMM_ANALYZER_DIAG").as_deref() == Ok("1") {
            Self::log_diagnostics(index, &variations, self.top_n, &*self.encoder);
        }

        if best.score.final_score < self.min_confidence {
            return AnalyzeOutput {
                flat: Vec::new(),
                compound: Vec::new(),
            };
        }

        Self::to_output(index, Some(best))
    }
}

impl CommandAnalyzer for PhoneticCommandAnalyzerV3 {
    fn analyze(&self, words: &[String]) -> Vec<RecognizedCommand> {
        let output = self.analyze_inner(words);
        if !output.compound.is_empty() {
            return output
                .compound
                .into_iter()
                .flat_map(|c| c.matched_leaves)
                .collect();
        }

        output
            .flat
            .into_iter()
            .filter(|c| c.confidence >= self.min_confidence)
            .collect()
    }

    fn analyze_compound(&self, words: &[String]) -> Vec<CompoundRecognizedCommand> {
        self.analyze_inner(words).compound
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::RussianPhoneticEncoder;
    use mech_comm_domain::CommandAction;

    fn make_analyzer(nodes: Vec<CommandNode>) -> PhoneticCommandAnalyzerV3 {
        PhoneticCommandAnalyzerV3::new(
            Arc::new(RwLock::new(nodes)),
            Box::new(RussianPhoneticEncoder),
            4,
            0.70,
            8,
            5,
            3,
        )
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

        let index = build_index(&[seq], &RussianPhoneticEncoder);
        assert_eq!(index.expanded_phrases.len(), 4);
        assert!(index
            .expanded_phrases
            .iter()
            .any(|p| p.phrase == "отряд атакуй"));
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
        let original_spans: Vec<(usize, usize)> =
            (0..tokens.len()).map(|idx| (idx, idx + 1)).collect();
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
        assert!(variations.iter().any(
            |v| v.text.split_whitespace().collect::<Vec<_>>() == vec!["атояд", "следуй", "на"]
        ));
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
        let index = build_index(&nodes, &RussianPhoneticEncoder);
        let top = PhoneticCommandAnalyzerV3::retrieve_top_candidates(
            &index,
            &RussianPhoneticEncoder.encode("атакуй"),
            1,
            2,
        );
        assert_eq!(top.len(), 2);
        assert_eq!(index.expanded_phrases[top[0].expanded_idx].leaf_ids[0], "b");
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
}
