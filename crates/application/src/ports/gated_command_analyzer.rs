use std::sync::Arc;

use mech_comm_domain::{CompoundRecognizedCommand, RecognizedCommand};
use tracing::info;

use crate::dto::CommandExecutionGateConfig;

use super::CommandAnalyzer;

pub struct GatedCommandAnalyzer {
    inner: Arc<dyn CommandAnalyzer>,
    execution_gate: CommandExecutionGateConfig,
}

impl GatedCommandAnalyzer {
    pub fn new(
        inner: Arc<dyn CommandAnalyzer>,
        execution_gate: CommandExecutionGateConfig,
    ) -> Self {
        Self {
            inner,
            execution_gate,
        }
    }

    fn allows_span(
        &self,
        utterance_words: usize,
        span: Option<(usize, usize)>,
        schema_ids: &[&str],
    ) -> bool {
        if !self.execution_gate.enabled
            || utterance_words < self.execution_gate.long_utterance_min_words
        {
            return true;
        }

        let Some((start, end)) = span else {
            info!(
                utterance_words,
                schema_ids = ?schema_ids,
                "command rejected by execution gate: missing word span in long utterance"
            );
            return false;
        };

        let end = end.min(utterance_words);
        if start >= end {
            info!(
                utterance_words,
                start,
                end,
                schema_ids = ?schema_ids,
                "command rejected by execution gate: invalid word span"
            );
            return false;
        }

        let matched_words = end - start;
        let extra_words = utterance_words.saturating_sub(matched_words);
        let coverage_ratio = matched_words as f32 / utterance_words as f32;
        let allowed = coverage_ratio >= self.execution_gate.min_coverage_ratio
            && extra_words <= self.execution_gate.max_extra_words;

        if !allowed {
            info!(
                utterance_words,
                matched_words,
                extra_words,
                coverage_ratio,
                min_coverage_ratio = self.execution_gate.min_coverage_ratio,
                max_extra_words = self.execution_gate.max_extra_words,
                schema_ids = ?schema_ids,
                "command rejected by execution gate: long utterance low coverage"
            );
        }

        allowed
    }
}

impl CommandAnalyzer for GatedCommandAnalyzer {
    fn analyze(&self, words: &[String]) -> Vec<RecognizedCommand> {
        self.inner
            .analyze(words)
            .into_iter()
            .filter(|cmd| {
                let schema_ids = [cmd.schema_id.as_str()];
                self.allows_span(words.len(), cmd.word_span, &schema_ids)
            })
            .collect()
    }

    fn analyze_compound(&self, words: &[String]) -> Vec<CompoundRecognizedCommand> {
        self.inner
            .analyze_compound(words)
            .into_iter()
            .filter(|cmd| {
                let schema_ids: Vec<&str> = cmd
                    .matched_leaves
                    .iter()
                    .map(|leaf| leaf.schema_id.as_str())
                    .collect();
                self.allows_span(words.len(), Some(cmd.word_span), &schema_ids)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use mech_comm_domain::RecognizedCommand;

    use super::*;

    struct FlatOnlyAnalyzer {
        commands: Vec<RecognizedCommand>,
    }

    impl CommandAnalyzer for FlatOnlyAnalyzer {
        fn analyze(&self, _words: &[String]) -> Vec<RecognizedCommand> {
            self.commands.clone()
        }
    }

    #[test]
    fn rejects_long_utterance_with_low_coverage() {
        let inner = Arc::new(FlatOnlyAnalyzer {
            commands: vec![RecognizedCommand::new_with_word_span(
                "fire",
                0.9,
                "огонь",
                Some((6, 7)),
            )
            .unwrap()],
        });
        let gated = GatedCommandAnalyzer::new(
            inner,
            CommandExecutionGateConfig {
                enabled: true,
                long_utterance_min_words: 4,
                min_coverage_ratio: 0.65,
                max_extra_words: 3,
            },
        );
        let words: Vec<String> = "это просто длинная фраза где случайно огонь"
            .split_whitespace()
            .map(String::from)
            .collect();

        let result = gated.analyze(&words);
        assert!(result.is_empty());
    }
}
