use std::sync::Arc;

use mech_comm_domain::{CompoundRecognizedCommand, RecognizedCommand};
use tracing::info;

use crate::dto::CommandExecutionGateConfig;

use super::{CommandAnalysis, CommandAnalyzer};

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
    fn prepare_profile(
        &self,
        nodes: &[mech_comm_domain::CommandNode],
    ) -> mech_comm_domain::AppResult<Box<dyn super::command_analyzer::PreparedCommandIndex>> {
        self.inner.prepare_profile(nodes)
    }

    fn analyze_all(&self, words: &[String]) -> CommandAnalysis {
        let mut result = self.inner.analyze_all(words);
        result.compound.retain(|cmd| {
            let schema_ids: Vec<&str> = cmd
                .matched_leaves
                .iter()
                .map(|leaf| leaf.schema_id.as_str())
                .collect();
            self.allows_span(words.len(), Some(cmd.word_span), &schema_ids)
        });
        result
            .flat
            .retain(|cmd| self.allows_span(words.len(), cmd.word_span, &[cmd.schema_id.as_str()]));
        result
    }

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
    use mech_comm_domain::{CompoundRecognizedCommand, RecognizedCommand};

    use super::*;

    struct FlatOnlyAnalyzer {
        commands: Vec<RecognizedCommand>,
    }

    impl CommandAnalyzer for FlatOnlyAnalyzer {
        fn analyze(&self, _words: &[String]) -> Vec<RecognizedCommand> {
            self.commands.clone()
        }
    }

    struct CompoundAnalyzer {
        compounds: Vec<CompoundRecognizedCommand>,
    }

    impl CommandAnalyzer for CompoundAnalyzer {
        fn analyze(&self, _words: &[String]) -> Vec<RecognizedCommand> {
            Vec::new()
        }

        fn analyze_compound(&self, _words: &[String]) -> Vec<CompoundRecognizedCommand> {
            self.compounds.clone()
        }
    }

    fn make_words(text: &str) -> Vec<String> {
        text.split_whitespace().map(String::from).collect()
    }

    fn flat_gate(cfg: CommandExecutionGateConfig, cmd: RecognizedCommand) -> GatedCommandAnalyzer {
        let inner = Arc::new(FlatOnlyAnalyzer {
            commands: vec![cmd],
        });
        GatedCommandAnalyzer::new(inner, cfg)
    }

    fn compound_gate(
        cfg: CommandExecutionGateConfig,
        compound: CompoundRecognizedCommand,
    ) -> GatedCommandAnalyzer {
        let inner = Arc::new(CompoundAnalyzer {
            compounds: vec![compound],
        });
        GatedCommandAnalyzer::new(inner, cfg)
    }

    fn compound_with_span(span: (usize, usize)) -> CompoundRecognizedCommand {
        let leaf = RecognizedCommand::new_with_word_span("leaf", 0.9, "x", Some((0, 1))).unwrap();
        CompoundRecognizedCommand::new("root", vec![leaf], 0.9, vec!["x".into()], span).unwrap()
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

    #[test]
    fn gate_disabled_allows_all() {
        let cmd =
            RecognizedCommand::new_with_word_span("fire", 0.9, "огонь", Some((6, 7))).unwrap();
        let gated = flat_gate(
            CommandExecutionGateConfig {
                enabled: false,
                long_utterance_min_words: 4,
                min_coverage_ratio: 0.65,
                max_extra_words: 3,
            },
            cmd,
        );
        let words = make_words("это просто длинная фраза где случайно огонь");

        let result = gated.analyze(&words);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].schema_id, "fire");
    }

    #[test]
    fn short_utterance_allows_all() {
        let cmd =
            RecognizedCommand::new_with_word_span("fire", 0.9, "огонь", Some((2, 3))).unwrap();
        let gated = flat_gate(
            CommandExecutionGateConfig {
                enabled: true,
                long_utterance_min_words: 4,
                min_coverage_ratio: 0.65,
                max_extra_words: 3,
            },
            cmd,
        );
        let words = make_words("раз два три");

        let result = gated.analyze(&words);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].schema_id, "fire");
    }

    #[test]
    fn long_utterance_high_coverage_accepts() {
        let cmd =
            RecognizedCommand::new_with_word_span("fire", 0.9, "огонь", Some((0, 3))).unwrap();
        let gated = flat_gate(
            CommandExecutionGateConfig {
                enabled: true,
                long_utterance_min_words: 4,
                min_coverage_ratio: 0.65,
                max_extra_words: 3,
            },
            cmd,
        );
        let words = make_words("раз два три четыре");

        let result = gated.analyze(&words);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].schema_id, "fire");
    }

    #[test]
    fn long_utterance_missing_span_rejected() {
        let cmd = RecognizedCommand::new_with_word_span("fire", 0.9, "огонь", None).unwrap();
        let gated = flat_gate(
            CommandExecutionGateConfig {
                enabled: true,
                long_utterance_min_words: 4,
                min_coverage_ratio: 0.65,
                max_extra_words: 3,
            },
            cmd,
        );
        let words = make_words("раз два три четыре пять");

        let result = gated.analyze(&words);
        assert!(result.is_empty());
    }

    #[test]
    fn coverage_at_threshold_accepted() {
        // 4 words, span (0,2) -> matched=2, coverage = 0.5 >= 0.5; extra = 2 <= 3.
        let cmd =
            RecognizedCommand::new_with_word_span("fire", 0.9, "огонь", Some((0, 2))).unwrap();
        let gated = flat_gate(
            CommandExecutionGateConfig {
                enabled: true,
                long_utterance_min_words: 4,
                min_coverage_ratio: 0.5,
                max_extra_words: 3,
            },
            cmd,
        );
        let words = make_words("раз два три четыре");

        let result = gated.analyze(&words);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].schema_id, "fire");
    }

    #[test]
    fn coverage_just_below_threshold_rejected() {
        // 4 words, span (0,1) -> matched=1, coverage = 0.25 < 0.5.
        let cmd =
            RecognizedCommand::new_with_word_span("fire", 0.9, "огонь", Some((0, 1))).unwrap();
        let gated = flat_gate(
            CommandExecutionGateConfig {
                enabled: true,
                long_utterance_min_words: 4,
                min_coverage_ratio: 0.5,
                max_extra_words: 3,
            },
            cmd,
        );
        let words = make_words("раз два три четыре");

        let result = gated.analyze(&words);
        assert!(result.is_empty());
    }

    #[test]
    fn extra_words_over_limit_rejected() {
        // 10 words, span (0,6) -> matched=6, coverage = 0.6 >= 0.5 (passes),
        // but extra = 4 > max_extra_words = 3 -> rejected on extra_words alone.
        let cmd =
            RecognizedCommand::new_with_word_span("fire", 0.9, "огонь", Some((0, 6))).unwrap();
        let gated = flat_gate(
            CommandExecutionGateConfig {
                enabled: true,
                long_utterance_min_words: 4,
                min_coverage_ratio: 0.5,
                max_extra_words: 3,
            },
            cmd,
        );
        let words = make_words("один два три четыре пять шесть семь восемь девять десять");

        let result = gated.analyze(&words);
        assert!(result.is_empty());
    }

    #[test]
    fn compound_high_coverage_accepted() {
        let compound = compound_with_span((0, 3));
        let gated = compound_gate(
            CommandExecutionGateConfig {
                enabled: true,
                long_utterance_min_words: 4,
                min_coverage_ratio: 0.65,
                max_extra_words: 3,
            },
            compound,
        );
        let words = make_words("раз два три четыре");

        let result = gated.analyze_compound(&words);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].root_id, "root");
    }

    #[test]
    fn compound_low_coverage_rejected() {
        let compound = compound_with_span((6, 7));
        let gated = compound_gate(
            CommandExecutionGateConfig {
                enabled: true,
                long_utterance_min_words: 4,
                min_coverage_ratio: 0.65,
                max_extra_words: 3,
            },
            compound,
        );
        let words = make_words("это просто длинная фраза где случайно огонь");

        let result = gated.analyze_compound(&words);
        assert!(result.is_empty());
    }

    #[test]
    fn compound_short_utterance_allows() {
        let compound = compound_with_span((0, 1));
        let gated = compound_gate(
            CommandExecutionGateConfig {
                enabled: true,
                long_utterance_min_words: 4,
                min_coverage_ratio: 0.65,
                max_extra_words: 3,
            },
            compound,
        );
        let words = make_words("раз два три");

        let result = gated.analyze_compound(&words);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].root_id, "root");
    }

    #[test]
    fn combined_gate_matches_independent_views_for_mixed_results() {
        struct Mixed(CommandAnalysis);
        impl CommandAnalyzer for Mixed {
            fn analyze(&self, _: &[String]) -> Vec<RecognizedCommand> {
                self.0.flat.clone()
            }
            fn analyze_compound(&self, _: &[String]) -> Vec<CompoundRecognizedCommand> {
                self.0.compound.clone()
            }
        }
        for enabled in [true, false] {
            for min_words in [2, 8] {
                let inner = Arc::new(Mixed(CommandAnalysis {
                    flat: vec![
                        RecognizedCommand::new_with_word_span("covered", 0.9, "a", Some((0, 3)))
                            .unwrap(),
                        RecognizedCommand::new_with_word_span("short", 0.9, "b", Some((3, 4)))
                            .unwrap(),
                        RecognizedCommand::new("missing_span", 0.9, "c").unwrap(),
                    ],
                    compound: vec![compound_with_span((0, 3)), compound_with_span((3, 4))],
                }));
                let gate = GatedCommandAnalyzer::new(
                    inner,
                    CommandExecutionGateConfig {
                        enabled,
                        long_utterance_min_words: min_words,
                        min_coverage_ratio: 0.65,
                        max_extra_words: 3,
                    },
                );
                let words = make_words("one two three four");
                let expected = CommandAnalysis {
                    compound: gate.analyze_compound(&words),
                    flat: gate.analyze(&words),
                };
                assert_eq!(gate.analyze_all(&words), expected);
            }
        }
    }
}
