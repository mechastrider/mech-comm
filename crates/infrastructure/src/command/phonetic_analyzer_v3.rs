use std::collections::HashMap;
use std::collections::HashSet;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, RwLock};

use mech_comm_application::dto::{Language, LanguageHandle};
use mech_comm_application::ports::{CommandAnalysis, CommandAnalyzer};
use mech_comm_domain::{CommandNode, CompoundRecognizedCommand, RecognizedCommand};

use super::phonetic_encoder::{
    levenshtein_similarity, EnglishPhoneticEncoder, PhoneticEncoder, RussianPhoneticEncoder,
};

mod config;
mod confusion;
mod index;
mod index_storage;
mod input;
mod prepared;
mod scoring;
mod slots;

#[cfg(test)]
mod tests;

use config::*;
use confusion::ConfusionIndex;
use index::{build_index, fingerprint_nodes};
use index_storage::{IndexedPhrase, PhraseStorage};
use prepared::{InputSegments, PreparedPhrase};

/// RU and EN filler lists coexist safely: their alphabets never overlap
/// within one utterance's tokens.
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
            | "please"
            | "okay"
            | "just"
            | "like"
            | "well"
            | "right"
            | "actually"
            | "really"
    )
}

fn encoder_for(lang: Language) -> Box<dyn PhoneticEncoder> {
    match lang {
        Language::Ru => Box::new(RussianPhoneticEncoder),
        Language::En => Box::new(EnglishPhoneticEncoder),
    }
}

/// Nodes fingerprint mixed with the language, so an encoder swap rebuilds
/// the index even when the command tree itself is unchanged.
fn fingerprint_for(nodes: &[CommandNode], lang: Language) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    fingerprint_nodes(nodes).hash(&mut h);
    lang.code().hash(&mut h);
    h.finish()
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

struct ExpandedPhrase<'a> {
    phrase: String,
    phrase_no_spaces: String,
    root_id: String,
    leaf_ids: Vec<String>,
    leaf_phrases: Vec<&'a PreparedPhrase>,
    word_count: usize,
    reject_subject_context_outside_span: bool,
}

struct CommandIndex {
    expanded_phrases: Vec<IndexedPhrase>,
    phrase_storage: PhraseStorage,
    expanded_by_word_count: HashMap<usize, Vec<usize>>,
    subject_directive_context_tokens: HashSet<String>,
    subject_directive_context_alias_tokens: HashSet<String>,
    subject_slot_phrases: Vec<SlotPhrase>,
    directive_slot_phrases: Vec<SlotPhrase>,
    confusion_patterns: ConfusionIndex,
    slot_subject_confusion_patterns: ConfusionIndex,
}

struct IndexCache {
    fingerprint: u64,
    prepared_language: Option<Language>,
    index: CommandIndex,
    encoder: Box<dyn PhoneticEncoder>,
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

#[derive(Hash, Eq, PartialEq)]
struct VariationKey {
    text: String,
    text_no_spaces: String,
    phonemes: String,
    segment_count: usize,
    original_start: usize,
    original_end: usize,
    confusion_count: usize,
}

impl From<&Variation> for VariationKey {
    fn from(variation: &Variation) -> Self {
        Self {
            text: variation.text.clone(),
            text_no_spaces: variation.text_no_spaces.clone(),
            phonemes: variation.phonemes.clone(),
            segment_count: variation.segment_count,
            original_start: variation.original_start,
            original_end: variation.original_end,
            confusion_count: variation.confusion_count,
        }
    }
}

#[derive(Clone)]
struct TokenHypothesis {
    tokens: Vec<String>,
    spans: Vec<(usize, usize)>,
    confusion_count: usize,
}

#[derive(Clone)]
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

#[derive(Default)]
struct InputGenerationStats {
    normalization_variants: usize,
    final_variations: usize,
    duplicate_variations: usize,
}

struct InputGenerationOutput {
    variations: Vec<Variation>,
    stats: InputGenerationStats,
}

#[derive(Default)]
struct RetrievalMetrics {
    calls: usize,
    candidate_comparisons: usize,
    length_pruned: usize,
    cache_hits: usize,
    cache_misses: usize,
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
    cache: Arc<RwLock<IndexCache>>,
    language: LanguageHandle,
    max_ngram_length: usize,
    min_confidence: f32,
    early_gate_max_words: usize,
    top_n: usize,
    short_word_max_len: usize,
}

impl PhoneticCommandAnalyzerV3 {
    pub fn new(
        command_nodes: Arc<RwLock<Vec<CommandNode>>>,
        language: LanguageHandle,
        max_ngram_length: usize,
        min_confidence: f32,
        early_gate_max_words: usize,
        top_n: usize,
        short_word_max_len: usize,
    ) -> Self {
        let snapshot = command_nodes.read().unwrap().clone();
        let lang = language.get();
        let fp = fingerprint_for(&snapshot, lang);
        let encoder = encoder_for(lang);
        let index = build_index(&snapshot, &*encoder, lang);

        tracing::info!(
            expanded = index.expanded_phrases.len(),
            language = lang.code(),
            "PhoneticCommandAnalyzerV3 initialized"
        );

        Self {
            command_nodes,
            cache: Arc::new(RwLock::new(IndexCache {
                fingerprint: fp,
                prepared_language: None,
                index,
                encoder,
            })),
            language,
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
        let nodes = self.command_nodes.read().unwrap();
        let lang = self
            .cache
            .read()
            .unwrap()
            .prepared_language
            .unwrap_or_else(|| self.language.get());
        let fp = fingerprint_for(&nodes, lang);
        {
            let r = self.cache.read().unwrap();
            if r.fingerprint == fp {
                return;
            }
        }
        let snapshot = nodes.clone();
        drop(nodes);
        let mut w = self.cache.write().unwrap();
        if w.fingerprint == fp {
            return;
        }
        w.encoder = encoder_for(lang);
        w.index = build_index(&snapshot, &*w.encoder, lang);
        w.fingerprint = fp;
        tracing::info!(
            expanded = w.index.expanded_phrases.len(),
            language = lang.code(),
            "PhoneticCommandAnalyzerV3 index rebuilt after profile/language change"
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

        let metrics_enabled = std::env::var("MECH_COMM_ANALYZER_METRICS").as_deref() == Ok("1");
        let analyze_started = std::time::Instant::now();

        let original_spans: Vec<(usize, usize)> =
            (0..tokens.len()).map(|idx| (idx, idx + 1)).collect();
        let variations_started = std::time::Instant::now();
        let input_output = Self::generate_input_variations_with_stats(
            index,
            &tokens,
            &original_spans,
            self.max_ngram_length,
            self.short_word_max_len,
            &*cache.encoder,
        );
        let variations_elapsed = variations_started.elapsed();
        let variations = input_output.variations;
        if variations.is_empty() {
            if metrics_enabled {
                Self::log_metrics(
                    words,
                    &input_output.stats,
                    variations_elapsed,
                    &RetrievalMetrics::default(),
                    std::time::Duration::ZERO,
                    analyze_started.elapsed(),
                );
            }
            return AnalyzeOutput {
                flat: Vec::new(),
                compound: Vec::new(),
            };
        }

        let retrieval_started = std::time::Instant::now();
        let mut retrieval_metrics = RetrievalMetrics::default();
        let best = Self::find_best_candidate_with_metrics(
            index,
            &variations,
            self.top_n,
            &*cache.encoder,
            &tokens,
            &mut retrieval_metrics,
        );
        let retrieval_elapsed = retrieval_started.elapsed();
        let Some(best) = best else {
            if metrics_enabled {
                Self::log_metrics(
                    words,
                    &input_output.stats,
                    variations_elapsed,
                    &retrieval_metrics,
                    retrieval_elapsed,
                    analyze_started.elapsed(),
                );
            }
            return AnalyzeOutput {
                flat: Vec::new(),
                compound: Vec::new(),
            };
        };

        if std::env::var("MECH_COMM_ANALYZER_DIAG").as_deref() == Ok("1") {
            Self::log_diagnostics(index, &variations, self.top_n, &*cache.encoder);
        }

        if best.score.final_score < self.min_confidence {
            if metrics_enabled {
                Self::log_metrics(
                    words,
                    &input_output.stats,
                    variations_elapsed,
                    &retrieval_metrics,
                    retrieval_elapsed,
                    analyze_started.elapsed(),
                );
            }
            return AnalyzeOutput {
                flat: Vec::new(),
                compound: Vec::new(),
            };
        }

        if metrics_enabled {
            Self::log_metrics(
                words,
                &input_output.stats,
                variations_elapsed,
                &retrieval_metrics,
                retrieval_elapsed,
                analyze_started.elapsed(),
            );
        }

        Self::to_output(index, best, &tokens)
    }

    fn log_metrics(
        words: &[String],
        input_stats: &InputGenerationStats,
        variations_elapsed: std::time::Duration,
        retrieval_metrics: &RetrievalMetrics,
        retrieval_elapsed: std::time::Duration,
        total_elapsed: std::time::Duration,
    ) {
        tracing::info!(
            words = words.len(),
            normalization_variants = input_stats.normalization_variants,
            final_variations = input_stats.final_variations,
            duplicate_variations = input_stats.duplicate_variations,
            retrieval_calls = retrieval_metrics.calls,
            candidate_comparisons = retrieval_metrics.candidate_comparisons,
            length_pruned = retrieval_metrics.length_pruned,
            cache_hits = retrieval_metrics.cache_hits,
            cache_misses = retrieval_metrics.cache_misses,
            variations_ms = variations_elapsed.as_secs_f64() * 1000.0,
            retrieval_ms = retrieval_elapsed.as_secs_f64() * 1000.0,
            total_ms = total_elapsed.as_secs_f64() * 1000.0,
            "analyzer v3 metrics"
        );
    }
}

impl CommandAnalyzer for PhoneticCommandAnalyzerV3 {
    fn prepare_profile(
        &self,
        nodes: &[CommandNode],
    ) -> mech_comm_domain::AppResult<
        Box<dyn mech_comm_application::ports::command_analyzer::PreparedCommandIndex>,
    > {
        let lang = self.language.get();
        let encoder = encoder_for(lang);
        let index = build_index(nodes, &*encoder, lang);
        Ok(Box::new(PreparedIndex {
            target: self.cache.clone(),
            cache: IndexCache {
                fingerprint: fingerprint_for(nodes, lang),
                prepared_language: Some(lang),
                index,
                encoder,
            },
        }))
    }

    fn analyze_all(&self, words: &[String]) -> CommandAnalysis {
        let output = self.analyze_inner(words);
        let flat = if output.compound.is_empty() {
            output
                .flat
                .into_iter()
                .filter(|c| c.confidence >= self.min_confidence)
                .collect()
        } else {
            output
                .compound
                .iter()
                .flat_map(|c| c.matched_leaves.iter().cloned())
                .collect()
        };
        CommandAnalysis {
            compound: output.compound,
            flat,
        }
    }

    fn analyze(&self, words: &[String]) -> Vec<RecognizedCommand> {
        self.analyze_all(words).flat
    }

    fn analyze_compound(&self, words: &[String]) -> Vec<CompoundRecognizedCommand> {
        self.analyze_inner(words).compound
    }
}

struct PreparedIndex {
    target: Arc<RwLock<IndexCache>>,
    cache: IndexCache,
}

impl mech_comm_application::ports::command_analyzer::PreparedCommandIndex for PreparedIndex {
    fn activate(self: Box<Self>) {
        let old = std::mem::replace(
            &mut *self.target.write().unwrap_or_else(|e| e.into_inner()),
            self.cache,
        );
        drop(old);
    }
}
