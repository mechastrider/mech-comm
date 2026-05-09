//! Command analyzer V2 using flattened phrase combinations (no recursive tree traversal).
//!
//! Pre-expands all phrase_variations combinations at initialization time.
//! Uses BK-tree for fuzzy lookup of first-word phonemes.
//!
//! Unlike a one-shot snapshot, this type holds the same `Arc<RwLock<Vec<CommandNode>>>`
//! as V1 and rebuilds its internal index when the preset tree changes (same pattern as
//! `UiController::on_preset_changed` updating shared buffers after bootstrap).

use std::cmp::Ordering;
use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::{Arc, RwLock};

use mech_comm_application::ports::CommandAnalyzer;
use mech_comm_domain::{CommandNode, CompoundRecognizedCommand, RecognizedCommand};

use super::phonetic_encoder::{levenshtein_similarity, PhoneticEncoder};

// ---------------------------------------------------------------------------
// BK-Tree
// ---------------------------------------------------------------------------

fn levenshtein_distance(s1: &str, s2: &str) -> usize {
    if s1 == s2 {
        return 0;
    }
    let c1: Vec<char> = s1.chars().collect();
    let c2: Vec<char> = s2.chars().collect();
    if c1.is_empty() {
        return c2.len();
    }
    if c2.is_empty() {
        return c1.len();
    }
    let mut prev: Vec<usize> = (0..=c2.len()).collect();
    for ch1 in &c1 {
        let mut curr = Vec::with_capacity(c2.len() + 1);
        curr.push(prev[0] + 1);
        for ch2 in c2.iter() {
            let cost = if ch1 == ch2 { 0 } else { 1 };
            let val = (prev[curr.len()] + 1)
                .min(curr[curr.len() - 1] + 1)
                .min(prev[curr.len() - 1] + cost);
            curr.push(val);
        }
        prev = curr;
    }
    *prev.last().unwrap()
}

struct BkTreeNode {
    word: String,
    children: HashMap<usize, BkTreeNode>,
}

struct BkTree {
    root: Option<BkTreeNode>,
    size: usize,
}

impl BkTree {
    fn new() -> Self {
        Self {
            root: None,
            size: 0,
        }
    }

    fn add(&mut self, word: &str) {
        if self.root.is_none() {
            self.root = Some(BkTreeNode {
                word: word.to_string(),
                children: HashMap::new(),
            });
            self.size = 1;
            return;
        }

        let mut node_ref = self.root.as_mut().unwrap();
        loop {
            let dist = levenshtein_distance(word, &node_ref.word);
            if dist == 0 {
                return;
            }
            match node_ref.children.entry(dist) {
                std::collections::hash_map::Entry::Occupied(entry) => {
                    node_ref = entry.into_mut();
                }
                std::collections::hash_map::Entry::Vacant(entry) => {
                    entry.insert(BkTreeNode {
                        word: word.to_string(),
                        children: HashMap::new(),
                    });
                    self.size += 1;
                    return;
                }
            }
        }
    }

    fn query(&self, word: &str, max_distance: usize) -> Vec<(String, usize)> {
        let Some(ref root) = self.root else {
            return Vec::new();
        };
        let mut results = Vec::new();
        let mut candidates = vec![root as &BkTreeNode];
        while let Some(node) = candidates.pop() {
            let dist = levenshtein_distance(word, &node.word);
            if dist <= max_distance {
                results.push((node.word.clone(), dist));
            }
            let low = dist.saturating_sub(max_distance);
            let high = dist + max_distance;
            for d in low..=high {
                if let Some(child) = node.children.get(&d) {
                    candidates.push(child);
                }
            }
        }
        results
    }
}

// ---------------------------------------------------------------------------
// Expanded phrases + indexes
// ---------------------------------------------------------------------------

struct ExpandedPhrase {
    phrase: String,
    root_id: String,
    root_priority: u32,
    leaf_ids: Vec<String>,
    leaf_phrases: Vec<Vec<String>>,
    phonemes: String,
    word_count: usize,
    #[allow(dead_code)]
    first_word_phonemes: String,
}

#[derive(Clone)]
struct NodeExpansion {
    phrase_parts: Vec<String>,
    leaf_ids: Vec<String>,
    leaf_phrases: Vec<Vec<String>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MatchMethod {
    Exact,
    Phoneme,
    Levenshtein,
}

impl MatchMethod {
    fn priority(self) -> u8 {
        match self {
            MatchMethod::Exact => 3,
            MatchMethod::Phoneme => 2,
            MatchMethod::Levenshtein => 1,
        }
    }
}

struct MatchCandidate {
    expanded_idx: usize,
    start_idx: usize,
    end_idx: usize,
    original_start_idx: usize,
    original_end_idx: usize,
    similarity: f32,
    leaf_consistency: f32,
    method: MatchMethod,
}

struct Ngram {
    phrase: String,
    start: usize,
    end: usize,
    original_start: usize,
    original_end: usize,
}

struct TokenAlias {
    from: &'static [&'static str],
    to: &'static [&'static str],
}

struct NormalizedTokens {
    tokens: Vec<String>,
    original_spans: Vec<(usize, usize)>,
}

struct CommandIndex {
    expanded_phrases: Vec<ExpandedPhrase>,
    bk_tree: BkTree,
    first_word_index: HashMap<String, Vec<usize>>,
    exact_phonemes_index: HashMap<String, Vec<usize>>,
    exact_phrase_index: HashMap<String, Vec<usize>>,
}

struct IndexCache {
    fingerprint: u64,
    index: CommandIndex,
}

const PHONETIC_TOKEN_ALIASES: &[TokenAlias] = &[
    TokenAlias {
        from: &["что", "я", "такой"],
        to: &["чарли", "атакуй"],
    },
    TokenAlias {
        from: &["что", "это", "такой"],
        to: &["чарли", "атакуй"],
    },
    TokenAlias {
        from: &["чарль"],
        to: &["чарли"],
    },
    TokenAlias {
        from: &["чайли"],
        to: &["чарли"],
    },
    TokenAlias {
        from: &["чайля"],
        to: &["чарли"],
    },
    TokenAlias {
        from: &["брава"],
        to: &["браво"],
    },
    TokenAlias {
        from: &["копьё"],
        to: &["копье"],
    },
    TokenAlias {
        from: &["а", "ты", "это"],
        to: &["отряд"],
    },
    TokenAlias {
        from: &["а", "даёт"],
        to: &["отряд"],
    },
    TokenAlias {
        from: &["а", "дает"],
        to: &["отряд"],
    },
    TokenAlias {
        from: &["а", "то", "я"],
        to: &["отряд"],
    },
];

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
    }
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
                for (child_idx, expansion_idx) in indices.iter().enumerate() {
                    let expansion = &children_expansions[child_idx][*expansion_idx];
                    phrases.extend(expansion.phrase_parts.clone());
                    leaves.extend(expansion.leaf_ids.clone());
                    leaf_phrases.extend(expansion.leaf_phrases.clone());
                }
                result.push(NodeExpansion {
                    phrase_parts: phrases,
                    leaf_ids: leaves,
                    leaf_phrases,
                });
            }

            result
        }
    }
}

fn build_index(nodes: &[CommandNode], encoder: &dyn PhoneticEncoder) -> CommandIndex {
    let mut idx = CommandIndex {
        expanded_phrases: Vec::new(),
        bk_tree: BkTree::new(),
        first_word_index: HashMap::new(),
        exact_phonemes_index: HashMap::new(),
        exact_phrase_index: HashMap::new(),
    };

    for node in nodes {
        let expansions = expand_node(node);
        for expansion in expansions {
            let phrase_parts = expansion.phrase_parts;
            let leaf_ids = expansion.leaf_ids;
            let leaf_phrases = expansion.leaf_phrases;
            let phrase = phrase_parts.join(" ");
            let phonemes = encoder.encode(&phrase);
            let word_count = phrase_parts.len();

            let first_word = phrase_parts.first().map(|s| s.as_str()).unwrap_or("");
            let first_word_phonemes = encoder.encode(first_word);

            let (root_id, root_priority) = node_id_and_priority(node);

            let ep_idx = idx.expanded_phrases.len();
            idx.expanded_phrases.push(ExpandedPhrase {
                phrase,
                root_id,
                root_priority,
                leaf_ids,
                leaf_phrases,
                phonemes,
                word_count,
                first_word_phonemes: first_word_phonemes.clone(),
            });

            idx.bk_tree.add(&first_word_phonemes);
            idx.first_word_index
                .entry(first_word_phonemes.clone())
                .or_default()
                .push(ep_idx);

            idx.exact_phonemes_index
                .entry(idx.expanded_phrases[ep_idx].phonemes.clone())
                .or_default()
                .push(ep_idx);

            idx.exact_phrase_index
                .entry(idx.expanded_phrases[ep_idx].phrase.clone())
                .or_default()
                .push(ep_idx);
        }
    }

    idx
}

fn fuzzy_compound_has_anchor(ngram_phrase: &str, expanded: &ExpandedPhrase) -> bool {
    if expanded.leaf_ids.len() <= 1 {
        return true;
    }

    let input_tokens: HashSet<&str> = ngram_phrase.split_whitespace().collect();
    if input_tokens.is_empty() {
        return false;
    }

    let mut subject_exact = 0usize;
    let mut has_single_word_directive = false;
    let mut non_subject_has_anchor = false;
    for (idx, leaf_phrase) in expanded.leaf_phrases.iter().enumerate() {
        let exact_positions: Vec<usize> = leaf_phrase
            .iter()
            .enumerate()
            .filter_map(|(pos, token)| input_tokens.contains(token.as_str()).then_some(pos))
            .collect();
        let exact = exact_positions.len();
        if idx == 0 {
            subject_exact = exact;
        }
        let has_specific_leaf_anchor = exact >= 2 || exact_positions.iter().any(|pos| *pos > 0);
        if idx > 0 && has_specific_leaf_anchor {
            non_subject_has_anchor = true;
        }
        if idx > 0 && leaf_phrase.len() == 1 {
            has_single_word_directive = true;
        }
    }

    non_subject_has_anchor || subject_exact >= 2 || (subject_exact > 0 && has_single_word_directive)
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
    let char_sim = levenshtein_similarity(&input_phrase, &leaf_phrase);
    let phoneme_sim = levenshtein_similarity(
        &encoder.encode(&input_phrase),
        &encoder.encode(&leaf_phrase),
    );
    char_sim.max(phoneme_sim)
}

fn leaf_partition_score(
    leaf_idx: usize,
    token_idx: usize,
    input_tokens: &[&str],
    leaf_phrases: &[Vec<String>],
    encoder: &dyn PhoneticEncoder,
    memo: &mut HashMap<(usize, usize), f32>,
) -> f32 {
    if leaf_idx == leaf_phrases.len() {
        return if token_idx == input_tokens.len() {
            0.0
        } else {
            f32::NEG_INFINITY
        };
    }

    if let Some(score) = memo.get(&(leaf_idx, token_idx)) {
        return *score;
    }

    let leaves_after = leaf_phrases.len() - leaf_idx - 1;
    if input_tokens.len().saturating_sub(token_idx) < leaves_after + 1 {
        return f32::NEG_INFINITY;
    }

    let leaf_len = leaf_phrases[leaf_idx].len().max(1);
    let remaining_limit = input_tokens.len() - token_idx - leaves_after;
    let max_segment_len = remaining_limit.min(leaf_len + 2);
    let mut best = f32::NEG_INFINITY;

    for segment_len in 1..=max_segment_len {
        let segment_end = token_idx + segment_len;
        let segment_score = leaf_segment_similarity(
            &input_tokens[token_idx..segment_end],
            &leaf_phrases[leaf_idx],
            encoder,
        );
        let rest_score = leaf_partition_score(
            leaf_idx + 1,
            segment_end,
            input_tokens,
            leaf_phrases,
            encoder,
            memo,
        );
        if rest_score.is_finite() {
            best = best.max(segment_score + rest_score);
        }
    }

    memo.insert((leaf_idx, token_idx), best);
    best
}

fn compound_leaf_consistency(
    ngram_phrase: &str,
    expanded: &ExpandedPhrase,
    encoder: &dyn PhoneticEncoder,
) -> f32 {
    if expanded.leaf_ids.len() <= 1 {
        return 1.0;
    }

    let input_tokens: Vec<&str> = ngram_phrase.split_whitespace().collect();
    if input_tokens.is_empty() || expanded.leaf_phrases.is_empty() {
        return 0.0;
    }

    let mut memo = HashMap::new();
    let score = leaf_partition_score(
        0,
        0,
        &input_tokens,
        &expanded.leaf_phrases,
        encoder,
        &mut memo,
    );

    if score.is_finite() {
        (score / expanded.leaf_phrases.len() as f32).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn candidate_rank_score(candidate: &MatchCandidate, expanded: &ExpandedPhrase) -> f32 {
    if expanded.leaf_ids.len() <= 1 {
        return candidate.similarity;
    }

    candidate.similarity * (0.75 + candidate.leaf_consistency * 0.25)
}

// ---------------------------------------------------------------------------
// Analyzer
// ---------------------------------------------------------------------------

pub struct PhoneticCommandAnalyzerV2 {
    command_nodes: Arc<RwLock<Vec<CommandNode>>>,
    cache: RwLock<IndexCache>,
    encoder: Box<dyn PhoneticEncoder>,
    phoneme_thresholds: Vec<f32>,
    levenshtein_thresholds: Vec<f32>,
    max_ngram_length: usize,
    min_confidence: f32,
}

impl PhoneticCommandAnalyzerV2 {
    pub fn new(
        command_nodes: Arc<RwLock<Vec<CommandNode>>>,
        encoder: Box<dyn PhoneticEncoder>,
        phoneme_thresholds: Vec<f32>,
        levenshtein_thresholds: Vec<f32>,
        max_ngram_length: usize,
        min_confidence: f32,
    ) -> Self {
        let phoneme_thresholds = if phoneme_thresholds.is_empty() {
            vec![0.90, 0.85, 0.80]
        } else {
            phoneme_thresholds
        };
        let levenshtein_thresholds = if levenshtein_thresholds.is_empty() {
            vec![0.85, 0.75, 0.70]
        } else {
            levenshtein_thresholds
        };

        let snapshot = command_nodes.read().unwrap().clone();
        let fp = fingerprint_nodes(&snapshot);
        let index = build_index(&snapshot, &*encoder);

        tracing::info!(
            expanded = index.expanded_phrases.len(),
            bk_tree_size = index.bk_tree.size,
            "PhoneticCommandAnalyzerV2 initialized"
        );

        Self {
            command_nodes,
            cache: RwLock::new(IndexCache {
                fingerprint: fp,
                index,
            }),
            encoder,
            phoneme_thresholds,
            levenshtein_thresholds,
            max_ngram_length: max_ngram_length.max(1),
            min_confidence,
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
            "PhoneticCommandAnalyzerV2 index rebuilt after preset change"
        );
    }

    fn tokenize(text: &str) -> Vec<String> {
        text.to_lowercase()
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { ' ' })
            .collect::<String>()
            .split_whitespace()
            .map(String::from)
            .collect()
    }

    fn normalize_tokens(tokens: &[String]) -> NormalizedTokens {
        let mut normalized = Vec::with_capacity(tokens.len());
        let mut original_spans = Vec::with_capacity(tokens.len());
        let mut idx = 0usize;

        while idx < tokens.len() {
            if let Some(alias) = PHONETIC_TOKEN_ALIASES.iter().find(|alias| {
                idx + alias.from.len() <= tokens.len()
                    && tokens[idx..idx + alias.from.len()]
                        .iter()
                        .map(String::as_str)
                        .eq(alias.from.iter().copied())
            }) {
                normalized.extend(alias.to.iter().map(|token| (*token).to_string()));
                original_spans.extend(std::iter::repeat_n(
                    (idx, idx + alias.from.len()),
                    alias.to.len(),
                ));
                idx += alias.from.len();
            } else {
                normalized.push(tokens[idx].clone());
                original_spans.push((idx, idx + 1));
                idx += 1;
            }
        }

        NormalizedTokens {
            tokens: normalized,
            original_spans,
        }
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
                let phrase = words[i..i + n].join(" ");
                ngrams.push(Ngram {
                    phrase,
                    start: i,
                    end: i + n,
                    original_start: original_spans[i].0,
                    original_end: original_spans[i + n - 1].1,
                });
            }
        }
        ngrams
    }

    fn find_candidates(
        index: &CommandIndex,
        encoder: &dyn PhoneticEncoder,
        phoneme_thresholds: &[f32],
        levenshtein_thresholds: &[f32],
        ngrams: &[Ngram],
    ) -> Vec<MatchCandidate> {
        let phoneme_threshold = |ngram_len: usize| -> f32 {
            let idx = ngram_len
                .saturating_sub(1)
                .min(phoneme_thresholds.len() - 1);
            phoneme_thresholds[idx]
        };
        let lev_threshold = |ngram_len: usize| -> f32 {
            let idx = ngram_len
                .saturating_sub(1)
                .min(levenshtein_thresholds.len() - 1);
            levenshtein_thresholds[idx]
        };

        let mut candidates = Vec::new();
        let mut covered_positions: HashSet<usize> = HashSet::new();

        for ngram in ngrams {
            let ngram_positions: HashSet<usize> = (ngram.start..ngram.end).collect();
            if ngram_positions.is_subset(&covered_positions) {
                continue;
            }

            let ngram_len = ngram.end - ngram.start;
            let ngram_phonemes = encoder.encode(&ngram.phrase);

            if let Some(indices) = index.exact_phrase_index.get(&ngram.phrase) {
                for &idx in indices {
                    let expanded = &index.expanded_phrases[idx];
                    if (ngram_len as isize - expanded.word_count as isize).unsigned_abs() <= 2 {
                        if !fuzzy_compound_has_anchor(&ngram.phrase, expanded) {
                            continue;
                        }
                        candidates.push(MatchCandidate {
                            expanded_idx: idx,
                            start_idx: ngram.start,
                            end_idx: ngram.end,
                            original_start_idx: ngram.original_start,
                            original_end_idx: ngram.original_end,
                            similarity: 1.0,
                            leaf_consistency: 1.0,
                            method: MatchMethod::Exact,
                        });
                        covered_positions.extend(ngram_positions.iter());
                        break;
                    }
                }
                if covered_positions.is_superset(&ngram_positions) {
                    continue;
                }
            }

            if let Some(indices) = index.exact_phonemes_index.get(&ngram_phonemes) {
                for &idx in indices {
                    let expanded = &index.expanded_phrases[idx];
                    if (ngram_len as isize - expanded.word_count as isize).unsigned_abs() <= 2 {
                        candidates.push(MatchCandidate {
                            expanded_idx: idx,
                            start_idx: ngram.start,
                            end_idx: ngram.end,
                            original_start_idx: ngram.original_start,
                            original_end_idx: ngram.original_end,
                            similarity: 1.0,
                            leaf_consistency: compound_leaf_consistency(
                                &ngram.phrase,
                                expanded,
                                encoder,
                            ),
                            method: MatchMethod::Phoneme,
                        });
                        covered_positions.extend(ngram_positions.iter());
                        break;
                    }
                }
                if covered_positions.is_superset(&ngram_positions) {
                    continue;
                }
            }

            let ph_threshold = phoneme_threshold(ngram_len);
            let lv_threshold = lev_threshold(ngram_len);

            let ngram_words: Vec<&str> = ngram.phrase.split_whitespace().collect();
            let first_word_phonemes = ngram_words
                .first()
                .map(|w| encoder.encode(w))
                .unwrap_or_default();

            let length = first_word_phonemes.len();
            let bk_max_distance = if length <= 3 {
                1
            } else if length <= 5 {
                2
            } else {
                3
            };

            let similar_first_words = index.bk_tree.query(&first_word_phonemes, bk_max_distance);

            let mut potential_indices: Vec<usize> = Vec::new();
            let mut seen: HashSet<usize> = HashSet::new();
            for (similar_phonemes, _) in &similar_first_words {
                if let Some(idxs) = index.first_word_index.get(similar_phonemes) {
                    for &idx in idxs {
                        if seen.insert(idx) {
                            potential_indices.push(idx);
                        }
                    }
                }
            }

            let scan_range: Vec<usize> = if potential_indices.is_empty() {
                (0..index.expanded_phrases.len()).collect()
            } else {
                potential_indices
            };

            for idx in scan_range {
                let expanded = &index.expanded_phrases[idx];
                if (ngram_len as isize - expanded.word_count as isize).unsigned_abs() > 2 {
                    continue;
                }

                if ngram.phrase == expanded.phrase || ngram_phonemes == expanded.phonemes {
                    continue;
                }

                let phoneme_sim = levenshtein_similarity(&ngram_phonemes, &expanded.phonemes);
                if phoneme_sim >= ph_threshold {
                    if !fuzzy_compound_has_anchor(&ngram.phrase, expanded) {
                        continue;
                    }
                    candidates.push(MatchCandidate {
                        expanded_idx: idx,
                        start_idx: ngram.start,
                        end_idx: ngram.end,
                        original_start_idx: ngram.original_start,
                        original_end_idx: ngram.original_end,
                        similarity: phoneme_sim,
                        leaf_consistency: compound_leaf_consistency(
                            &ngram.phrase,
                            expanded,
                            encoder,
                        ),
                        method: MatchMethod::Phoneme,
                    });
                    continue;
                }

                let char_sim = levenshtein_similarity(&ngram.phrase, &expanded.phrase);
                if char_sim >= lv_threshold {
                    if !fuzzy_compound_has_anchor(&ngram.phrase, expanded) {
                        continue;
                    }
                    candidates.push(MatchCandidate {
                        expanded_idx: idx,
                        start_idx: ngram.start,
                        end_idx: ngram.end,
                        original_start_idx: ngram.original_start,
                        original_end_idx: ngram.original_end,
                        similarity: char_sim,
                        leaf_consistency: compound_leaf_consistency(
                            &ngram.phrase,
                            expanded,
                            encoder,
                        ),
                        method: MatchMethod::Levenshtein,
                    });
                }
            }
        }

        candidates
    }

    fn resolve_overlaps(
        index: &CommandIndex,
        candidates: Vec<MatchCandidate>,
    ) -> Vec<MatchCandidate> {
        if candidates.is_empty() {
            return Vec::new();
        }

        let mut sorted = candidates;
        sorted.sort_by(|a, b| {
            let a_expanded = &index.expanded_phrases[a.expanded_idx];
            let b_expanded = &index.expanded_phrases[b.expanded_idx];

            let a_len = a.end_idx - a.start_idx;
            let b_len = b.end_idx - b.start_idx;
            let a_rank_score = candidate_rank_score(a, a_expanded);
            let b_rank_score = candidate_rank_score(b, b_expanded);

            b.method
                .priority()
                .cmp(&a.method.priority())
                .then_with(|| {
                    let a_exact = if a_len == a_expanded.word_count { 1 } else { 0 };
                    let b_exact = if b_len == b_expanded.word_count { 1 } else { 0 };
                    b_exact.cmp(&a_exact)
                })
                .then_with(|| {
                    b_rank_score
                        .partial_cmp(&a_rank_score)
                        .unwrap_or(Ordering::Equal)
                })
                .then_with(|| b_len.cmp(&a_len))
                .then_with(|| b_expanded.root_priority.cmp(&a_expanded.root_priority))
        });

        let mut result = Vec::new();
        let mut used_positions: HashSet<usize> = HashSet::new();

        for candidate in sorted {
            let positions: Vec<usize> = (candidate.start_idx..candidate.end_idx).collect();
            if positions.iter().all(|p| !used_positions.contains(p)) {
                used_positions.extend(positions);
                result.push(candidate);
            }
        }

        result.sort_by_key(|c| c.start_idx);
        result
    }

    fn to_recognized_commands(
        index: &CommandIndex,
        candidates: Vec<MatchCandidate>,
    ) -> Vec<RecognizedCommand> {
        let mut result = Vec::new();

        for candidate in candidates {
            let confidence = candidate.similarity.clamp(0.0, 1.0);
            let expanded = &index.expanded_phrases[candidate.expanded_idx];

            if expanded.leaf_ids.len() == 1 {
                if let Ok(cmd) = RecognizedCommand::new_with_word_span(
                    &expanded.leaf_ids[0],
                    confidence,
                    &expanded.phrase,
                    Some((candidate.original_start_idx, candidate.original_end_idx)),
                ) {
                    result.push(cmd);
                }
            } else {
                for leaf_id in &expanded.leaf_ids {
                    if let Ok(cmd) = RecognizedCommand::new_with_word_span(
                        leaf_id,
                        confidence,
                        &expanded.phrase,
                        Some((candidate.original_start_idx, candidate.original_end_idx)),
                    ) {
                        result.push(cmd);
                    }
                }
            }
        }

        result
    }

    fn to_compound_commands(
        index: &CommandIndex,
        candidates: Vec<MatchCandidate>,
    ) -> Vec<CompoundRecognizedCommand> {
        let mut result = Vec::new();

        for candidate in candidates {
            let confidence = candidate.similarity.clamp(0.0, 1.0);
            let expanded = &index.expanded_phrases[candidate.expanded_idx];

            if expanded.leaf_ids.len() <= 1 {
                continue;
            }

            let leaves: Vec<RecognizedCommand> = expanded
                .leaf_ids
                .iter()
                .filter_map(|leaf_id| {
                    RecognizedCommand::new_with_word_span(
                        leaf_id,
                        confidence,
                        &expanded.phrase,
                        Some((candidate.original_start_idx, candidate.original_end_idx)),
                    )
                    .ok()
                })
                .collect();

            let matched_words: Vec<String> = expanded
                .phrase
                .split_whitespace()
                .map(String::from)
                .collect();

            if let Ok(cmd) = CompoundRecognizedCommand::new(
                &expanded.root_id,
                leaves,
                confidence,
                matched_words,
                (candidate.original_start_idx, candidate.original_end_idx),
            ) {
                result.push(cmd);
            }
        }

        result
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

        let text = words.join(" ");
        let tokens = Self::tokenize(&text);
        if tokens.is_empty() {
            return AnalyzeOutput {
                flat: Vec::new(),
                compound: Vec::new(),
            };
        }

        let normalized = Self::normalize_tokens(&tokens);
        if normalized.tokens.is_empty() {
            return AnalyzeOutput {
                flat: Vec::new(),
                compound: Vec::new(),
            };
        }

        let ngrams = Self::generate_ngrams(
            &normalized.tokens,
            &normalized.original_spans,
            self.max_ngram_length,
        );
        if ngrams.is_empty() {
            return AnalyzeOutput {
                flat: Vec::new(),
                compound: Vec::new(),
            };
        }

        let candidates = Self::find_candidates(
            index,
            &*self.encoder,
            &self.phoneme_thresholds,
            &self.levenshtein_thresholds,
            &ngrams,
        );
        if std::env::var("MECH_COMM_ANALYZER_DIAG").as_deref() == Ok("1") {
            let mut dbg: Vec<&MatchCandidate> = candidates.iter().collect();
            dbg.sort_by(|a, b| {
                b.similarity
                    .partial_cmp(&a.similarity)
                    .unwrap_or(Ordering::Equal)
                    .then_with(|| b.method.priority().cmp(&a.method.priority()))
            });
            for c in dbg.into_iter().take(10) {
                let ex = &index.expanded_phrases[c.expanded_idx];
                let ngram_phrase = normalized.tokens[c.start_idx..c.end_idx].join(" ");
                let anchor_quality = if ex.leaf_ids.len() <= 1 {
                    255
                } else if fuzzy_compound_has_anchor(&ngram_phrase, ex) {
                    1
                } else {
                    0
                };
                tracing::info!(
                    root = %ex.root_id,
                    leaves = ?ex.leaf_ids,
                    phrase = %ex.phrase,
                    ngram = %ngram_phrase,
                    method = ?c.method,
                    similarity = c.similarity,
                    leaf_consistency = c.leaf_consistency,
                    rank_score = candidate_rank_score(c, ex),
                    anchor_quality,
                    span_start = c.start_idx,
                    span_end = c.end_idx,
                    original_span_start = c.original_start_idx,
                    original_span_end = c.original_end_idx,
                    "analyzer candidate"
                );
            }
        }
        if candidates.is_empty() {
            return AnalyzeOutput {
                flat: Vec::new(),
                compound: Vec::new(),
            };
        }

        let non_overlapping = Self::resolve_overlaps(index, candidates);

        let mut flat_candidates = Vec::new();
        let mut compound_candidates = Vec::new();
        for c in non_overlapping {
            let expanded = &index.expanded_phrases[c.expanded_idx];
            if expanded.leaf_ids.len() == 1 {
                flat_candidates.push(c);
            } else {
                compound_candidates.push(c);
            }
        }

        let flat = Self::to_recognized_commands(index, flat_candidates);
        let compound = Self::to_compound_commands(index, compound_candidates);

        AnalyzeOutput { flat, compound }
    }
}

struct AnalyzeOutput {
    flat: Vec<RecognizedCommand>,
    compound: Vec<CompoundRecognizedCommand>,
}

impl CommandAnalyzer for PhoneticCommandAnalyzerV2 {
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
        let output = self.analyze_inner(words);

        if !output.compound.is_empty() {
            return output.compound;
        }
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::RussianPhoneticEncoder;
    use mech_comm_domain::CommandAction;

    fn make_analyzer(nodes: Vec<CommandNode>) -> PhoneticCommandAnalyzerV2 {
        PhoneticCommandAnalyzerV2::new(
            Arc::new(RwLock::new(nodes)),
            Box::new(RussianPhoneticEncoder),
            vec![0.90, 0.85, 0.80],
            vec![0.85, 0.75, 0.70],
            4,
            0.70,
        )
    }

    fn expanded_compound(leaf_phrases: &[&[&str]]) -> ExpandedPhrase {
        let leaf_phrases: Vec<Vec<String>> = leaf_phrases
            .iter()
            .map(|leaf| leaf.iter().map(|token| (*token).to_string()).collect())
            .collect();
        let phrase_parts: Vec<String> = leaf_phrases
            .iter()
            .flat_map(|leaf| leaf.iter().cloned())
            .collect();

        ExpandedPhrase {
            phrase: phrase_parts.join(" "),
            root_id: "order".to_string(),
            root_priority: 1,
            leaf_ids: (0..leaf_phrases.len())
                .map(|idx| format!("leaf_{idx}"))
                .collect(),
            leaf_phrases,
            phonemes: String::new(),
            word_count: phrase_parts.len(),
            first_word_phonemes: String::new(),
        }
    }

    #[test]
    fn normalize_tokens_maps_stt_aliases_to_otrjad() {
        let tokens =
            PhoneticCommandAnalyzerV2::tokenize("а ты это такой а даёт за мной а то я надо");
        let normalized = PhoneticCommandAnalyzerV2::normalize_tokens(&tokens);

        assert_eq!(
            normalized.tokens,
            vec!["отряд", "такой", "отряд", "за", "мной", "отряд", "надо"]
        );
        assert_eq!(
            normalized.original_spans,
            vec![(0, 3), (3, 4), (4, 6), (6, 7), (7, 8), (8, 11), (11, 12)]
        );
    }

    #[test]
    fn normalize_tokens_maps_stt_aliases_for_lancemates() {
        let tokens = PhoneticCommandAnalyzerV2::tokenize(
            "брава такой чарль атакуй чайли атакуй чайля такой что это такой что я такой копьё такой",
        );
        let normalized = PhoneticCommandAnalyzerV2::normalize_tokens(&tokens);

        assert_eq!(
            normalized.tokens,
            vec![
                "браво",
                "такой",
                "чарли",
                "атакуй",
                "чарли",
                "атакуй",
                "чарли",
                "такой",
                "чарли",
                "атакуй",
                "чарли",
                "атакуй",
                "копье",
                "такой",
            ]
        );
    }

    #[test]
    fn compound_leaf_consistency_rewards_ordered_leaf_match() {
        let encoder = RussianPhoneticEncoder;
        let expanded = expanded_compound(&[&["отряд"], &["за", "мной"]]);

        let split_subject = compound_leaf_consistency("то яд за мной", &expanded, &encoder);
        let noisy_subject = compound_leaf_consistency("а даёт за мной", &expanded, &encoder);

        assert!(
            split_subject > noisy_subject,
            "split_subject={split_subject}, noisy_subject={noisy_subject}"
        );
        assert!(split_subject > 0.75, "split_subject={split_subject}");
    }

    #[test]
    fn compound_leaf_consistency_penalizes_unrelated_compound_noise() {
        let encoder = RussianPhoneticEncoder;
        let expanded = expanded_compound(&[&["отряд"], &["атакуй", "цель"]]);

        let fuzzy_command = compound_leaf_consistency("отряд такой цель", &expanded, &encoder);
        let unrelated = compound_leaf_consistency("а ты это такой", &expanded, &encoder);

        assert!(
            fuzzy_command > unrelated,
            "fuzzy_command={fuzzy_command}, unrelated={unrelated}"
        );
    }

    #[test]
    fn exact_single_word() {
        let leaf = CommandNode::leaf(
            "fire",
            vec!["огонь".into()],
            CommandAction::key_press("f"),
            10,
            "",
        )
        .unwrap();
        let analyzer = make_analyzer(vec![leaf]);
        let result = analyzer.analyze(&["огонь".into()]);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].schema_id, "fire");
    }

    #[test]
    fn phoneme_match_vowel_swap() {
        let leaf = CommandNode::leaf(
            "fire",
            vec!["огонь".into()],
            CommandAction::key_press("f"),
            10,
            "",
        )
        .unwrap();
        let analyzer = make_analyzer(vec![leaf]);
        let result = analyzer.analyze(&["агонь".into()]);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].schema_id, "fire");
    }

    #[test]
    fn compound_sequence_match() {
        let seq = CommandNode::sequence(
            "order",
            vec![
                CommandNode::leaf(
                    "to_all",
                    vec!["команда всем".into()],
                    CommandAction::key_press("f1"),
                    1,
                    "",
                )
                .unwrap(),
                CommandNode::leaf(
                    "attack",
                    vec!["атакуй".into()],
                    CommandAction::key_press("f2"),
                    1,
                    "",
                )
                .unwrap(),
            ],
        )
        .unwrap();
        let analyzer = make_analyzer(vec![seq]);
        let result = analyzer.analyze_compound(&["команда".into(), "всем".into(), "атакуй".into()]);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].root_id, "order");
        assert_eq!(result[0].matched_leaves.len(), 2);
    }

    #[test]
    fn compound_partial_fails() {
        let seq = CommandNode::sequence(
            "order",
            vec![
                CommandNode::leaf(
                    "to_all",
                    vec!["команда всем".into()],
                    CommandAction::key_press("f1"),
                    1,
                    "",
                )
                .unwrap(),
                CommandNode::leaf(
                    "attack",
                    vec!["атакуй".into()],
                    CommandAction::key_press("f2"),
                    1,
                    "",
                )
                .unwrap(),
            ],
        )
        .unwrap();
        let analyzer = make_analyzer(vec![seq]);
        let result =
            analyzer.analyze_compound(&["команда".into(), "всем".into(), "защищайся".into()]);
        assert!(result.is_empty());
    }

    #[test]
    fn index_rebuilds_when_nodes_change() {
        let arc = Arc::new(RwLock::new(vec![CommandNode::leaf(
            "a",
            vec!["alpha".into()],
            CommandAction::key_press("a"),
            1,
            "",
        )
        .unwrap()]));
        let analyzer = PhoneticCommandAnalyzerV2::new(
            Arc::clone(&arc),
            Box::new(RussianPhoneticEncoder),
            vec![0.90, 0.85, 0.80],
            vec![0.85, 0.75, 0.70],
            4,
            0.70,
        );
        assert_eq!(analyzer.analyze(&["alpha".into()]).len(), 1);

        *arc.write().unwrap() = vec![CommandNode::leaf(
            "b",
            vec!["beta".into()],
            CommandAction::key_press("b"),
            1,
            "",
        )
        .unwrap()];

        assert!(analyzer.analyze(&["alpha".into()]).is_empty());
        assert_eq!(analyzer.analyze(&["beta".into()]).len(), 1);
    }

    #[test]
    fn bk_tree_basic() {
        let mut tree = BkTree::new();
        tree.add("atakuj");
        tree.add("atakai");
        let results = tree.query("atakuj", 1);
        assert!(results.iter().any(|(w, _)| w == "atakuj"));
        let results2 = tree.query("atakuj", 2);
        assert!(results2.iter().any(|(w, _)| w == "atakai"));
    }
}
