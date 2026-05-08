mod grammar;
mod phonetic_analyzer;
mod phonetic_analyzer_v2;
mod phonetic_analyzer_v3;
mod phonetic_encoder;
pub mod preset_repository;
pub mod system_commands;

use std::sync::{Arc, RwLock};

use mech_comm_application::dto::{CommandAnalyzerConfig, CommandAnalyzerVersion};
use mech_comm_application::ports::CommandAnalyzer;
use mech_comm_domain::{CommandNode, CommandSchema};

pub use grammar::whole_command_phrases;
pub use phonetic_analyzer::{top_level_leaf_schemas, PhoneticCommandAnalyzer};
pub use phonetic_analyzer_v2::PhoneticCommandAnalyzerV2;
pub use phonetic_analyzer_v3::PhoneticCommandAnalyzerV3;
pub use phonetic_encoder::{levenshtein_similarity, PhoneticEncoder, RussianPhoneticEncoder};
pub use preset_repository::JsonPresetRepository;
pub use system_commands::{
    merge_nodes_with_system, merge_schemas_with_system, system_command_entries, SystemCommandEntry,
    SYSTEM_COMMAND_PRIORITY,
};

/// Factory function that creates the appropriate command analyzer based on config version.
pub fn create_command_analyzer(
    schemas: Arc<RwLock<Vec<CommandSchema>>>,
    command_nodes: Arc<RwLock<Vec<CommandNode>>>,
    config: &CommandAnalyzerConfig,
    min_confidence: f32,
) -> Arc<dyn CommandAnalyzer> {
    match config.version {
        CommandAnalyzerVersion::V1 => {
            tracing::info!("Using PhoneticCommandAnalyzer V1 (recursive tree)");
            Arc::new(
                PhoneticCommandAnalyzer::new(
                    schemas,
                    command_nodes,
                    Box::new(RussianPhoneticEncoder),
                    min_confidence,
                )
                .with_phoneme_thresholds(config.phoneme_thresholds.clone())
                .with_levenshtein_thresholds(config.levenshtein_thresholds.clone())
                .with_max_ngram_length(config.max_ngram_length),
            )
        }
        CommandAnalyzerVersion::V2 => {
            tracing::info!("Using PhoneticCommandAnalyzer V2 (expanded phrases + BK-tree)");
            Arc::new(PhoneticCommandAnalyzerV2::new(
                Arc::clone(&command_nodes),
                Box::new(RussianPhoneticEncoder),
                config.phoneme_thresholds.clone(),
                config.levenshtein_thresholds.clone(),
                config.max_ngram_length,
                min_confidence,
            ))
        }
        CommandAnalyzerVersion::V3 => {
            tracing::info!("Using PhoneticCommandAnalyzer V3 (greedy variations)");
            Arc::new(PhoneticCommandAnalyzerV3::new(
                Arc::clone(&command_nodes),
                Box::new(RussianPhoneticEncoder),
                config.max_ngram_length,
                min_confidence,
                config.v3.early_gate_max_words,
                config.v3.top_n,
                config.v3.short_word_max_len,
            ))
        }
    }
}
