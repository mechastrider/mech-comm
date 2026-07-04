mod grammar;
mod phonetic_analyzer_v3;
mod phonetic_encoder;
pub mod profile_composition;
pub mod profile_repository;
pub mod system_commands;

use std::sync::{Arc, RwLock};

use mech_comm_application::dto::{CommandAnalyzerConfig, LanguageHandle};
use mech_comm_application::ports::CommandAnalyzer;
use mech_comm_domain::CommandNode;

pub use grammar::whole_command_phrases;
pub use phonetic_analyzer_v3::PhoneticCommandAnalyzerV3;
pub use phonetic_encoder::{
    levenshtein_similarity, EnglishPhoneticEncoder, PhoneticEncoder, RussianPhoneticEncoder,
};
pub use profile_composition::InfrastructureProfileComposition;
pub use profile_repository::JsonProfileRepository;
pub use system_commands::{
    merge_nodes_with_system, merge_schemas_with_system, system_command_entries, SystemCommandEntry,
    SYSTEM_COMMAND_PRIORITY,
};

/// Factory function that creates the v3 command analyzer.
pub fn create_command_analyzer(
    command_nodes: Arc<RwLock<Vec<CommandNode>>>,
    config: &CommandAnalyzerConfig,
    min_confidence: f32,
    language: LanguageHandle,
) -> Arc<dyn CommandAnalyzer> {
    tracing::info!("Using PhoneticCommandAnalyzer V3 (greedy variations)");
    Arc::new(PhoneticCommandAnalyzerV3::new(
        Arc::clone(&command_nodes),
        language,
        config.max_ngram_length,
        min_confidence,
        config.v3.early_gate_max_words,
        config.v3.top_n,
        config.v3.short_word_max_len,
    ))
}
