use std::collections::HashMap;
use std::collections::HashSet;
use std::sync::{Arc, RwLock};

use mech_comm_application::ports::CommandAnalyzer;
use mech_comm_domain::{CommandNode, CompoundRecognizedCommand, RecognizedCommand};

use super::phonetic_encoder::{levenshtein_similarity, PhoneticEncoder};

mod config;
mod confusion;
mod index;
mod input;
mod scoring;
mod slots;

#[cfg(test)]
mod tests;

use config::*;
use index::{build_index, fingerprint_nodes};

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
