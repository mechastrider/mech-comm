use std::cmp::Ordering;
use std::collections::HashSet;

use mech_comm_application::ports::CommandAnalyzer;
use mech_comm_domain::{CommandSchema, RecognizedCommand};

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

pub struct PhoneticCommandAnalyzer {
    schemas: Vec<CommandSchema>,
    encoder: Box<dyn PhoneticEncoder>,
    phrase_index: Vec<PrecomputedPhrase>,
    phoneme_thresholds: Vec<f32>,
    levenshtein_thresholds: Vec<f32>,
    max_ngram_length: usize,
    min_confidence: f32,
}

impl PhoneticCommandAnalyzer {
    pub fn new(
        schemas: Vec<CommandSchema>,
        encoder: Box<dyn PhoneticEncoder>,
        min_confidence: f32,
    ) -> Self {
        let phrase_index = Self::build_phrase_index(&schemas, &*encoder);
        Self {
            schemas,
            encoder,
            phrase_index,
            phoneme_thresholds: DEFAULT_PHONEME_THRESHOLDS.to_vec(),
            levenshtein_thresholds: DEFAULT_LEVENSHTEIN_THRESHOLDS.to_vec(),
            max_ngram_length: DEFAULT_MAX_NGRAM,
            min_confidence,
        }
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

    fn find_candidates(&self, ngrams: &[Ngram]) -> Vec<MatchCandidate> {
        let mut candidates = Vec::new();

        for ngram in ngrams {
            let ngram_len = ngram.end - ngram.start;
            let ph_threshold = self.phoneme_threshold(ngram_len);
            let lev_threshold = self.levenshtein_threshold(ngram_len);
            let ngram_phonemes = self.encoder.encode(&ngram.phrase);

            for entry in &self.phrase_index {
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

    fn resolve_overlaps(&self, candidates: Vec<MatchCandidate>) -> Vec<MatchCandidate> {
        if candidates.is_empty() {
            return Vec::new();
        }

        let mut sorted = candidates;
        sorted.sort_by(|a, b| {
            self.schemas[b.schema_idx]
                .priority
                .cmp(&self.schemas[a.schema_idx].priority)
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

        let candidates = self.find_candidates(&ngrams);
        if candidates.is_empty() {
            return Vec::new();
        }

        let non_overlapping = self.resolve_overlaps(candidates);

        non_overlapping
            .into_iter()
            .filter(|c| c.similarity >= self.min_confidence)
            .filter_map(|c| {
                let schema = &self.schemas[c.schema_idx];
                RecognizedCommand::new(schema.id.clone(), c.similarity, c.phrase).ok()
            })
            .collect()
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
        PhoneticCommandAnalyzer::new(test_schemas(), Box::new(RussianPhoneticEncoder), 0.70)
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
            PhoneticCommandAnalyzer::new(schemas, Box::new(RussianPhoneticEncoder), 0.70);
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
            PhoneticCommandAnalyzer::new(schemas, Box::new(RussianPhoneticEncoder), 0.99)
                .with_levenshtein_thresholds(vec![0.30])
                .with_phoneme_thresholds(vec![0.30]);
        let result = analyzer.analyze(&["совсемдругое".into()]);
        assert!(result.is_empty());
    }

    #[test]
    fn no_schemas_returns_empty() {
        let analyzer =
            PhoneticCommandAnalyzer::new(Vec::new(), Box::new(RussianPhoneticEncoder), 0.70);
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
