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
    similarity: f32,
    method: MatchMethod,
}

struct Ngram {
    phrase: String,
    start: usize,
    end: usize,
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

    fn generate_ngrams(words: &[String], max_n: usize) -> Vec<Ngram> {
        let num_words = words.len();
        let mut ngrams = Vec::new();
        for n in (1..=max_n.min(num_words)).rev() {
            for i in 0..=num_words - n {
                let phrase = words[i..i + n].join(" ");
                ngrams.push(Ngram {
                    phrase,
                    start: i,
                    end: i + n,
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
                            similarity: 1.0,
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
                            similarity: 1.0,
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
                        similarity: phoneme_sim,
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
                        similarity: char_sim,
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

            b.method
                .priority()
                .cmp(&a.method.priority())
                .then_with(|| {
                    let a_exact = if a_len == a_expanded.word_count { 1 } else { 0 };
                    let b_exact = if b_len == b_expanded.word_count { 1 } else { 0 };
                    b_exact.cmp(&a_exact)
                })
                .then_with(|| {
                    b.similarity
                        .partial_cmp(&a.similarity)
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
                    Some((candidate.start_idx, candidate.end_idx)),
                ) {
                    result.push(cmd);
                }
            } else {
                for leaf_id in &expanded.leaf_ids {
                    if let Ok(cmd) = RecognizedCommand::new_with_word_span(
                        leaf_id,
                        confidence,
                        &expanded.phrase,
                        Some((candidate.start_idx, candidate.end_idx)),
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
                        Some((candidate.start_idx, candidate.end_idx)),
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
                (candidate.start_idx, candidate.end_idx),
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

        let ngrams = Self::generate_ngrams(&tokens, self.max_ngram_length);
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
                let ngram_phrase = tokens[c.start_idx..c.end_idx].join(" ");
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
                    anchor_quality,
                    span_start = c.start_idx,
                    span_end = c.end_idx,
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
