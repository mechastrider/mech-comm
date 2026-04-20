use std::cmp::Ordering;
use std::collections::HashSet;
use std::sync::{Arc, RwLock};

use mech_comm_application::ports::CommandAnalyzer;
use mech_comm_domain::{CommandNode, CommandSchema, CompoundRecognizedCommand, RecognizedCommand};

use super::phonetic_encoder::{levenshtein_similarity, PhoneticEncoder};

const DEFAULT_PHONEME_THRESHOLDS: &[f32] = &[0.90, 0.85, 0.80];
const DEFAULT_LEVENSHTEIN_THRESHOLDS: &[f32] = &[0.85, 0.75, 0.70];
const DEFAULT_MAX_NGRAM: usize = 4;

struct PrecomputedPhrase {
    schema_idx: usize,
    phrase_lower: String,
    phonemes: String,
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
    schema_idx: usize,
    phrase: String,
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

struct NodeMatchResult {
    matched: bool,
    end_pos: usize,
    leaves: Vec<RecognizedCommand>,
    confidence: f32,
    matched_words: Vec<String>,
    method_priority: u8,
}

impl NodeMatchResult {
    fn unmatched(end_pos: usize) -> Self {
        Self {
            matched: false,
            end_pos,
            leaves: Vec::new(),
            confidence: 0.0,
            matched_words: Vec::new(),
            method_priority: 0,
        }
    }
}

/// Leaf commands at preset root (not nested inside sequence/oneOf), for flat n-gram matching — same rule as Python prototype.
pub fn top_level_leaf_schemas(nodes: &[CommandNode]) -> Vec<CommandSchema> {
    let mut out = Vec::new();
    for n in nodes {
        if let CommandNode::Leaf {
            id,
            phrase_variations,
            action,
            priority,
            description,
        } = n
        {
            if let Ok(s) = CommandSchema::new(
                id.clone(),
                phrase_variations.clone(),
                action.clone(),
                *priority,
                description.clone(),
            ) {
                out.push(s);
            }
        }
    }
    out
}

pub struct PhoneticCommandAnalyzer {
    schemas: Arc<RwLock<Vec<CommandSchema>>>,
    command_nodes: Arc<RwLock<Vec<CommandNode>>>,
    encoder: Box<dyn PhoneticEncoder>,
    phoneme_thresholds: Vec<f32>,
    levenshtein_thresholds: Vec<f32>,
    max_ngram_length: usize,
    min_confidence: f32,
}

impl PhoneticCommandAnalyzer {
    pub fn new(
        schemas: Arc<RwLock<Vec<CommandSchema>>>,
        command_nodes: Arc<RwLock<Vec<CommandNode>>>,
        encoder: Box<dyn PhoneticEncoder>,
        min_confidence: f32,
    ) -> Self {
        Self {
            schemas,
            command_nodes,
            encoder,
            phoneme_thresholds: DEFAULT_PHONEME_THRESHOLDS.to_vec(),
            levenshtein_thresholds: DEFAULT_LEVENSHTEIN_THRESHOLDS.to_vec(),
            max_ngram_length: DEFAULT_MAX_NGRAM,
            min_confidence,
        }
    }

    /// Test / simple wiring helper.
    pub fn new_flat_only(
        schemas: Vec<CommandSchema>,
        encoder: Box<dyn PhoneticEncoder>,
        min_confidence: f32,
    ) -> Self {
        Self::new(
            Arc::new(RwLock::new(schemas)),
            Arc::new(RwLock::new(Vec::new())),
            encoder,
            min_confidence,
        )
    }

    pub fn with_phoneme_thresholds(mut self, thresholds: Vec<f32>) -> Self {
        if !thresholds.is_empty() {
            self.phoneme_thresholds = thresholds;
        }
        self
    }

    pub fn with_levenshtein_thresholds(mut self, thresholds: Vec<f32>) -> Self {
        if !thresholds.is_empty() {
            self.levenshtein_thresholds = thresholds;
        }
        self
    }

    pub fn with_max_ngram_length(mut self, n: usize) -> Self {
        self.max_ngram_length = n.max(1);
        self
    }

    fn build_phrase_index(
        schemas: &[CommandSchema],
        encoder: &dyn PhoneticEncoder,
    ) -> Vec<PrecomputedPhrase> {
        let mut index = Vec::new();
        for (idx, schema) in schemas.iter().enumerate() {
            for phrase in &schema.phrase_variations {
                let lower = phrase.to_lowercase();
                let lower = lower.trim();
                if lower.is_empty() {
                    continue;
                }
                let phonemes = encoder.encode(lower);
                index.push(PrecomputedPhrase {
                    schema_idx: idx,
                    phrase_lower: lower.to_string(),
                    phonemes,
                });
            }
        }
        index
    }

    fn phoneme_threshold(&self, ngram_len: usize) -> f32 {
        let idx = ngram_len
            .saturating_sub(1)
            .min(self.phoneme_thresholds.len() - 1);
        self.phoneme_thresholds[idx]
    }

    fn levenshtein_threshold(&self, ngram_len: usize) -> f32 {
        let idx = ngram_len
            .saturating_sub(1)
            .min(self.levenshtein_thresholds.len() - 1);
        self.levenshtein_thresholds[idx]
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
        for n in 1..=max_n.min(num_words) {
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
        &self,
        phrase_index: &[PrecomputedPhrase],
        ngrams: &[Ngram],
    ) -> Vec<MatchCandidate> {
        let mut candidates = Vec::new();

        for ngram in ngrams {
            let ngram_len = ngram.end - ngram.start;
            let ph_threshold = self.phoneme_threshold(ngram_len);
            let lev_threshold = self.levenshtein_threshold(ngram_len);
            let ngram_phonemes = self.encoder.encode(&ngram.phrase);

            for entry in phrase_index {
                if ngram.phrase == entry.phrase_lower {
                    candidates.push(MatchCandidate {
                        schema_idx: entry.schema_idx,
                        phrase: ngram.phrase.clone(),
                        start_idx: ngram.start,
                        end_idx: ngram.end,
                        similarity: 1.0,
                        method: MatchMethod::Exact,
                    });
                    continue;
                }

                if ngram_phonemes == entry.phonemes {
                    candidates.push(MatchCandidate {
                        schema_idx: entry.schema_idx,
                        phrase: ngram.phrase.clone(),
                        start_idx: ngram.start,
                        end_idx: ngram.end,
                        similarity: 1.0,
                        method: MatchMethod::Phoneme,
                    });
                    continue;
                }

                let phoneme_sim = levenshtein_similarity(&ngram_phonemes, &entry.phonemes);
                if phoneme_sim >= ph_threshold {
                    candidates.push(MatchCandidate {
                        schema_idx: entry.schema_idx,
                        phrase: ngram.phrase.clone(),
                        start_idx: ngram.start,
                        end_idx: ngram.end,
                        similarity: phoneme_sim,
                        method: MatchMethod::Phoneme,
                    });
                    continue;
                }

                let char_sim = levenshtein_similarity(&ngram.phrase, &entry.phrase_lower);
                if char_sim >= lev_threshold {
                    candidates.push(MatchCandidate {
                        schema_idx: entry.schema_idx,
                        phrase: ngram.phrase.clone(),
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
        schemas: &[CommandSchema],
        candidates: Vec<MatchCandidate>,
    ) -> Vec<MatchCandidate> {
        if candidates.is_empty() {
            return Vec::new();
        }

        let mut sorted = candidates;
        sorted.sort_by(|a, b| {
            schemas[b.schema_idx]
                .priority
                .cmp(&schemas[a.schema_idx].priority)
                .then_with(|| b.method.priority().cmp(&a.method.priority()))
                .then_with(|| {
                    b.similarity
                        .partial_cmp(&a.similarity)
                        .unwrap_or(Ordering::Equal)
                })
                .then_with(|| (b.end_idx - b.start_idx).cmp(&(a.end_idx - a.start_idx)))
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

    fn flat_schemas_for_index(&self) -> Vec<CommandSchema> {
        let nodes = self.command_nodes.read().unwrap();
        let schemas_lock = self.schemas.read().unwrap();
        if nodes.is_empty() {
            schemas_lock.clone()
        } else {
            top_level_leaf_schemas(&nodes)
        }
    }

    fn match_leaf_at(
        &self,
        leaf_id: &str,
        phrase_variations: &[String],
        words: &[String],
        start_pos: usize,
    ) -> NodeMatchResult {
        let mut best: Option<(f32, MatchMethod, usize, String, Vec<String>)> = None;
        let max_words = words.len().saturating_sub(start_pos);
        if max_words == 0 {
            return NodeMatchResult::unmatched(start_pos);
        }
        let max_n = self.max_ngram_length.min(max_words);
        for n in 1..=max_n {
            let end_pos = start_pos + n;
            let ngram_phrase = words[start_pos..end_pos].join(" ");
            let ngram_len = n;
            let ph_threshold = self.phoneme_threshold(ngram_len);
            let lev_threshold = self.levenshtein_threshold(ngram_len);
            let ngram_phonemes = self.encoder.encode(&ngram_phrase);

            for phrase_var in phrase_variations {
                let phrase_lower = phrase_var.to_lowercase();
                let phrase_lower = phrase_lower.trim();
                if phrase_lower.is_empty() {
                    continue;
                }

                let mut consider = |sim: f32, method: MatchMethod| {
                    let better = match &best {
                        None => true,
                        Some((best_sim, best_method, _, _, _)) => {
                            sim > *best_sim
                                || (sim == *best_sim && method.priority() > best_method.priority())
                        }
                    };
                    if better {
                        let matched_tokens = words[start_pos..end_pos].to_vec();
                        best = Some((sim, method, end_pos, ngram_phrase.clone(), matched_tokens));
                    }
                };

                if ngram_phrase == phrase_lower {
                    consider(1.0, MatchMethod::Exact);
                    continue;
                }

                let ref_phonemes = self.encoder.encode(phrase_lower);
                if ngram_phonemes == ref_phonemes {
                    consider(1.0, MatchMethod::Phoneme);
                    continue;
                }

                let phoneme_sim = levenshtein_similarity(&ngram_phonemes, &ref_phonemes);
                if phoneme_sim >= ph_threshold {
                    consider(phoneme_sim, MatchMethod::Phoneme);
                    continue;
                }

                let char_sim = levenshtein_similarity(&ngram_phrase, phrase_lower);
                if char_sim >= lev_threshold {
                    consider(char_sim, MatchMethod::Levenshtein);
                }
            }
        }

        if let Some((sim, method, end_pos, phrase, matched_words)) = best {
            if let Ok(leaf) = RecognizedCommand::new_with_word_span(
                leaf_id,
                sim,
                phrase,
                Some((start_pos, end_pos)),
            ) {
                return NodeMatchResult {
                    matched: true,
                    end_pos,
                    leaves: vec![leaf],
                    confidence: sim,
                    matched_words,
                    method_priority: method.priority(),
                };
            }
        }
        NodeMatchResult::unmatched(start_pos)
    }

    fn match_node(
        &self,
        node: &CommandNode,
        words: &[String],
        start_pos: usize,
    ) -> NodeMatchResult {
        match node {
            CommandNode::Leaf {
                id,
                phrase_variations,
                ..
            } => self.match_leaf_at(id, phrase_variations, words, start_pos),
            CommandNode::Sequence { children, .. } => {
                self.match_sequence(children, words, start_pos)
            }
            CommandNode::OneOf { children, .. } => self.match_one_of(children, words, start_pos),
        }
    }

    fn match_sequence(
        &self,
        children: &[CommandNode],
        words: &[String],
        start_pos: usize,
    ) -> NodeMatchResult {
        let mut cur = start_pos;
        let mut all_leaves = Vec::new();
        let mut confs = Vec::new();
        let mut all_words = Vec::new();
        for child in children {
            let r = self.match_node(child, words, cur);
            if !r.matched {
                return NodeMatchResult::unmatched(start_pos);
            }
            all_leaves.extend(r.leaves);
            confs.push(r.confidence);
            all_words.extend(r.matched_words);
            cur = r.end_pos;
        }
        let avg = confs.iter().sum::<f32>() / confs.len().max(1) as f32;
        NodeMatchResult {
            matched: true,
            end_pos: cur,
            leaves: all_leaves,
            confidence: avg,
            matched_words: all_words,
            method_priority: 2,
        }
    }

    fn match_one_of(
        &self,
        children: &[CommandNode],
        words: &[String],
        start_pos: usize,
    ) -> NodeMatchResult {
        for child in children {
            let r = self.match_node(child, words, start_pos);
            if r.matched {
                return r;
            }
        }
        NodeMatchResult::unmatched(start_pos)
    }

    fn match_compound_commands(
        &self,
        roots: &[CommandNode],
        words: &[String],
    ) -> Vec<CompoundRecognizedCommand> {
        let mut results = Vec::new();
        let mut used: HashSet<usize> = HashSet::new();
        for start in 0..words.len() {
            if used.contains(&start) {
                continue;
            }
            let mut best: Option<(f32, u8, CompoundRecognizedCommand)> = None;
            for node in roots {
                let m = self.match_node(node, words, start);
                if !m.matched {
                    continue;
                }
                let positions: Vec<usize> = (start..m.end_pos).collect();
                if positions.iter().any(|p| used.contains(p)) {
                    continue;
                }
                let Ok(cmd) = CompoundRecognizedCommand::new(
                    node.id(),
                    m.leaves.clone(),
                    m.confidence,
                    m.matched_words.clone(),
                    (start, m.end_pos),
                ) else {
                    continue;
                };
                let score = (m.confidence, m.method_priority);
                let replace = match &best {
                    None => true,
                    Some((c, mp, _)) => score > (*c, *mp),
                };
                if replace {
                    best = Some((m.confidence, m.method_priority, cmd));
                }
            }
            if let Some((_, _, cmd)) = best {
                let (s, e) = cmd.word_span;
                used.extend(s..e);
                results.push(cmd);
            }
        }
        results
    }
}

impl CommandAnalyzer for PhoneticCommandAnalyzer {
    fn analyze(&self, words: &[String]) -> Vec<RecognizedCommand> {
        if words.is_empty() {
            return Vec::new();
        }

        let text = words.join(" ");
        let tokens = Self::tokenize(&text);
        if tokens.is_empty() {
            return Vec::new();
        }

        let ngrams = Self::generate_ngrams(&tokens, self.max_ngram_length);
        if ngrams.is_empty() {
            return Vec::new();
        }

        let schemas = self.flat_schemas_for_index();
        if schemas.is_empty() {
            return Vec::new();
        }
        let phrase_index = Self::build_phrase_index(&schemas, &*self.encoder);

        let candidates = self.find_candidates(&phrase_index, &ngrams);
        if candidates.is_empty() {
            return Vec::new();
        }

        let non_overlapping = Self::resolve_overlaps(&schemas, candidates);

        non_overlapping
            .into_iter()
            .filter(|c| c.similarity >= self.min_confidence)
            .filter_map(|c| {
                let schema = &schemas[c.schema_idx];
                RecognizedCommand::new_with_word_span(
                    schema.id.clone(),
                    c.similarity,
                    c.phrase,
                    Some((c.start_idx, c.end_idx)),
                )
                .ok()
            })
            .collect()
    }

    fn analyze_compound(&self, words: &[String]) -> Vec<CompoundRecognizedCommand> {
        let roots = self.command_nodes.read().unwrap();
        if roots.is_empty() || words.is_empty() {
            return Vec::new();
        }
        let text = words.join(" ");
        let tokens = Self::tokenize(&text);
        if tokens.is_empty() {
            return Vec::new();
        }
        self.match_compound_commands(&roots, &tokens)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::RussianPhoneticEncoder;
    use mech_comm_domain::CommandAction;
    use proptest::prelude::*;

    fn test_schemas() -> Vec<CommandSchema> {
        vec![
            CommandSchema::new(
                "fire",
                vec!["огонь".into(), "стрелять".into(), "открыть огонь".into()],
                CommandAction::key_press("f"),
                10,
                "Fire weapon",
            )
            .unwrap(),
            CommandSchema::new(
                "reload",
                vec!["перезарядка".into(), "перезарядить".into()],
                CommandAction::key_press("r"),
                10,
                "Reload weapon",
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
        ]
    }

    fn create_test_analyzer() -> PhoneticCommandAnalyzer {
        PhoneticCommandAnalyzer::new_flat_only(
            test_schemas(),
            Box::new(RussianPhoneticEncoder),
            0.70,
        )
    }

    #[test]
    fn exact_match_single_word() {
        let analyzer = create_test_analyzer();
        let result = analyzer.analyze(&["огонь".into()]);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].schema_id, "fire");
        assert!((result[0].confidence - 1.0).abs() < f32::EPSILON);
        assert_eq!(result[0].source_text, "огонь");
    }

    #[test]
    fn exact_match_alternative_phrase() {
        let analyzer = create_test_analyzer();
        let result = analyzer.analyze(&["стрелять".into()]);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].schema_id, "fire");
        assert!((result[0].confidence - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn phoneme_exact_match_vowel_swap() {
        let analyzer = create_test_analyzer();
        let result = analyzer.analyze(&["агонь".into()]);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].schema_id, "fire");
        assert!((result[0].confidence - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn multi_word_exact_match() {
        let analyzer = create_test_analyzer();
        let result = analyzer.analyze(&["открыть".into(), "огонь".into()]);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].schema_id, "fire");
        assert!((result[0].confidence - 1.0).abs() < f32::EPSILON);
        assert_eq!(result[0].source_text, "открыть огонь");
    }

    #[test]
    fn multiple_commands_in_phrase() {
        let analyzer = create_test_analyzer();
        let result = analyzer.analyze(&["огонь".into(), "перезарядка".into()]);
        assert_eq!(result.len(), 2);
        assert_eq!(result[0].schema_id, "fire");
        assert_eq!(result[1].schema_id, "reload");
    }

    #[test]
    fn empty_input_returns_empty() {
        let analyzer = create_test_analyzer();
        let result: Vec<RecognizedCommand> = analyzer.analyze(&[]);
        assert!(result.is_empty());
    }

    #[test]
    fn irrelevant_input_returns_empty() {
        let analyzer = create_test_analyzer();
        let result = analyzer.analyze(&["привет".into(), "мир".into()]);
        assert!(result.is_empty());
    }

    #[test]
    fn whitespace_only_returns_empty() {
        let analyzer = create_test_analyzer();
        let result = analyzer.analyze(&["   ".into()]);
        assert!(result.is_empty());
    }

    #[test]
    fn punctuation_stripped() {
        let analyzer = create_test_analyzer();
        let result = analyzer.analyze(&["огонь!".into()]);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].schema_id, "fire");
    }

    #[test]
    fn case_insensitive() {
        let analyzer = create_test_analyzer();
        let result = analyzer.analyze(&["ОГОНЬ".into()]);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].schema_id, "fire");
    }

    #[test]
    fn priority_resolves_conflict() {
        let schemas = vec![
            CommandSchema::new(
                "fire_low",
                vec!["огонь".into()],
                CommandAction::key_press("f"),
                5,
                "Fire low priority",
            )
            .unwrap(),
            CommandSchema::new(
                "fire_high",
                vec!["огонь".into()],
                CommandAction::key_press("F"),
                20,
                "Fire high priority",
            )
            .unwrap(),
        ];
        let analyzer =
            PhoneticCommandAnalyzer::new_flat_only(schemas, Box::new(RussianPhoneticEncoder), 0.70);
        let result = analyzer.analyze(&["огонь".into()]);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].schema_id, "fire_high");
    }

    #[test]
    fn levenshtein_fuzzy_match() {
        let analyzer = create_test_analyzer()
            .with_levenshtein_thresholds(vec![0.50])
            .with_phoneme_thresholds(vec![0.50]);
        let result = analyzer.analyze(&["агонь".into()]);
        assert!(!result.is_empty());
        assert_eq!(result[0].schema_id, "fire");
        assert!(result[0].confidence > 0.0);
    }

    #[test]
    fn min_confidence_filters_weak_matches() {
        let schemas = vec![CommandSchema::new(
            "test",
            vec!["тестоваякоманда".into()],
            CommandAction::key_press("t"),
            10,
            "Test",
        )
        .unwrap()];
        let analyzer =
            PhoneticCommandAnalyzer::new_flat_only(schemas, Box::new(RussianPhoneticEncoder), 0.99)
                .with_levenshtein_thresholds(vec![0.30])
                .with_phoneme_thresholds(vec![0.30]);
        let result = analyzer.analyze(&["совсемдругое".into()]);
        assert!(result.is_empty());
    }

    #[test]
    fn no_schemas_returns_empty() {
        let analyzer = PhoneticCommandAnalyzer::new_flat_only(
            Vec::new(),
            Box::new(RussianPhoneticEncoder),
            0.70,
        );
        let result = analyzer.analyze(&["огонь".into()]);
        assert!(result.is_empty());
    }

    #[test]
    fn duplicate_word_deduplication() {
        let analyzer = create_test_analyzer();
        let result = analyzer.analyze(&["огонь".into(), "огонь".into()]);
        assert_eq!(result.len(), 2);
        assert_eq!(result[0].schema_id, "fire");
        assert_eq!(result[1].schema_id, "fire");
    }

    #[test]
    fn attack_command_exact() {
        let analyzer = create_test_analyzer();
        let result = analyzer.analyze(&["атакуй".into()]);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].schema_id, "attack");
    }

    #[test]
    fn attack_command_phoneme_variant() {
        let analyzer = create_test_analyzer();
        let result = analyzer.analyze(&["атака".into()]);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].schema_id, "attack");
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
        let analyzer = PhoneticCommandAnalyzer::new(
            Arc::new(RwLock::new(vec![])),
            Arc::new(RwLock::new(vec![seq])),
            Box::new(RussianPhoneticEncoder),
            0.70,
        );
        let r = analyzer.analyze_compound(&["команда".into(), "всем".into(), "атакуй".into()]);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].root_id, "order");
        assert_eq!(r[0].matched_leaves.len(), 2);
        assert_eq!(r[0].matched_leaves[0].schema_id, "to_all");
        assert_eq!(r[0].matched_leaves[1].schema_id, "attack");
    }

    #[test]
    fn compound_sequence_partial_fails() {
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
        let analyzer = PhoneticCommandAnalyzer::new(
            Arc::new(RwLock::new(vec![])),
            Arc::new(RwLock::new(vec![seq])),
            Box::new(RussianPhoneticEncoder),
            0.70,
        );
        let r = analyzer.analyze_compound(&["команда".into(), "всем".into(), "защищайся".into()]);
        assert!(r.is_empty());
    }

    #[test]
    fn compound_one_of_first_wins() {
        let one = CommandNode::one_of(
            "target",
            vec![
                CommandNode::leaf(
                    "all",
                    vec!["всем".into()],
                    CommandAction::key_press("f1"),
                    1,
                    "",
                )
                .unwrap(),
                CommandNode::leaf(
                    "first",
                    vec!["первому".into()],
                    CommandAction::key_press("f2"),
                    1,
                    "",
                )
                .unwrap(),
            ],
        )
        .unwrap();
        let analyzer = PhoneticCommandAnalyzer::new(
            Arc::new(RwLock::new(vec![])),
            Arc::new(RwLock::new(vec![one])),
            Box::new(RussianPhoneticEncoder),
            0.70,
        );
        let r = analyzer.analyze_compound(&["всем".into()]);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].matched_leaves.len(), 1);
        assert_eq!(r[0].matched_leaves[0].schema_id, "all");
    }

    #[test]
    fn compound_nested_sequence_one_of() {
        let seq = CommandNode::sequence(
            "order",
            vec![
                CommandNode::one_of(
                    "target",
                    vec![
                        CommandNode::leaf(
                            "all",
                            vec!["всем".into()],
                            CommandAction::key_press("f1"),
                            1,
                            "",
                        )
                        .unwrap(),
                        CommandNode::leaf(
                            "first",
                            vec!["первому".into()],
                            CommandAction::key_press("f2"),
                            1,
                            "",
                        )
                        .unwrap(),
                    ],
                )
                .unwrap(),
                CommandNode::one_of(
                    "action",
                    vec![
                        CommandNode::leaf(
                            "attack",
                            vec!["атакуй".into()],
                            CommandAction::key_press("1"),
                            1,
                            "",
                        )
                        .unwrap(),
                        CommandNode::leaf(
                            "defend",
                            vec!["защищайся".into()],
                            CommandAction::key_press("2"),
                            1,
                            "",
                        )
                        .unwrap(),
                    ],
                )
                .unwrap(),
            ],
        )
        .unwrap();
        let analyzer = PhoneticCommandAnalyzer::new(
            Arc::new(RwLock::new(vec![])),
            Arc::new(RwLock::new(vec![seq])),
            Box::new(RussianPhoneticEncoder),
            0.70,
        );
        let r1 = analyzer.analyze_compound(&["всем".into(), "атакуй".into()]);
        assert_eq!(r1.len(), 1);
        assert_eq!(r1[0].matched_leaves[0].schema_id, "all");
        assert_eq!(r1[0].matched_leaves[1].schema_id, "attack");

        let r2 = analyzer.analyze_compound(&["первому".into(), "защищайся".into()]);
        assert_eq!(r2.len(), 1);
        assert_eq!(r2[0].matched_leaves[0].schema_id, "first");
        assert_eq!(r2[0].matched_leaves[1].schema_id, "defend");
    }

    proptest! {
        #[test]
        fn proptest_deterministic(words: Vec<String>) {
            let analyzer = create_test_analyzer();
            let result1 = analyzer.analyze(&words);
            let result2 = analyzer.analyze(&words);
            prop_assert_eq!(result1, result2);
        }

        #[test]
        fn proptest_confidence_in_range(words: Vec<String>) {
            let analyzer = create_test_analyzer();
            let result = analyzer.analyze(&words);
            for cmd in &result {
                prop_assert!(cmd.confidence >= 0.0 && cmd.confidence <= 1.0);
            }
        }
    }
}
