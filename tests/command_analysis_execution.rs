use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};

use mech_comm_application::dto::{
    AppConfig, CommandExecutionGateConfig, Language, LanguageHandle, PipelineEvent,
};
use mech_comm_application::ports::{
    CommandAnalysis, CommandAnalyzer, EventSink, GatedCommandAnalyzer, KeyboardController,
    NoopSystemCommandEffects, ProfileRepository,
};
use mech_comm_application::use_cases::{ExecuteCommandOptions, ExecuteCommandUseCase};
use mech_comm_domain::{AppResult, CommandAction, RecognizedCommand};
use mech_comm_infrastructure::command::{
    merge_nodes_with_system, JsonProfileRepository, PhoneticCommandAnalyzerV3,
};

struct CombinedOnly {
    inner: Arc<PhoneticCommandAnalyzerV3>,
    calls: AtomicUsize,
}

impl CommandAnalyzer for CombinedOnly {
    fn analyze(&self, _: &[String]) -> Vec<RecognizedCommand> {
        panic!("executor/gate must use the combined method")
    }

    fn analyze_all(&self, words: &[String]) -> CommandAnalysis {
        self.calls.fetch_add(1, Ordering::Relaxed);
        self.inner.analyze_all(words)
    }
}

#[derive(Default)]
struct RecordingKeyboard(Mutex<Vec<CommandAction>>);

impl KeyboardController for RecordingKeyboard {
    fn tap(&self, key: &str) -> AppResult<()> {
        self.0.lock().unwrap().push(CommandAction::key_press(key));
        Ok(())
    }
    fn press(&self, _: &str) -> AppResult<()> {
        panic!("unexpected press")
    }
    fn release(&self, _: &str) -> AppResult<()> {
        panic!("unexpected release")
    }
    fn combo(&self, keys: &[String]) -> AppResult<()> {
        self.0.lock().unwrap().push(CommandAction::Combo {
            keys: keys.to_vec(),
        });
        Ok(())
    }
    fn hold(&self, key: &str, duration_ms: u64) -> AppResult<()> {
        self.0.lock().unwrap().push(CommandAction::KeyHold {
            key: key.into(),
            duration_ms,
        });
        Ok(())
    }
}

struct Sink;
impl EventSink for Sink {
    fn emit(&self, _: PipelineEvent) {}
}

type RecognitionCase = (&'static str, &'static [&'static str], f32, (usize, usize));

#[test]
fn stt_text_executes_once_with_original_scores_spans_and_order() {
    for lang in [Language::Ru, Language::En] {
        let handle = LanguageHandle::new(lang);
        let repo = JsonProfileRepository::with_language(
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("profiles"),
            handle.clone(),
        );
        let schemas = repo.load_profile("mw5mercs.default").unwrap();
        let nodes =
            merge_nodes_with_system(repo.load_profile_nodes("mw5mercs.default").unwrap(), lang);
        let config = AppConfig::default().command_analyzer;
        let raw = Arc::new(PhoneticCommandAnalyzerV3::new(
            Arc::new(RwLock::new(nodes)),
            handle,
            config.max_ngram_length,
            config.min_confidence,
            config.v3.early_gate_max_words,
            config.v3.top_n,
            config.v3.short_word_max_len,
        ));
        let counted = Arc::new(CombinedOnly {
            inner: raw.clone(),
            calls: AtomicUsize::new(0),
        });
        let gated = Arc::new(GatedCommandAnalyzer::new(
            counted.clone(),
            config.execution_gate,
        ));
        let keyboard = Arc::new(RecordingKeyboard::default());
        let executor = ExecuteCommandUseCase::new(
            keyboard.clone(),
            gated,
            Arc::new(Sink),
            Arc::new(RwLock::new(schemas.clone())),
            ExecuteCommandOptions::new(config.min_confidence),
            Arc::new(AtomicBool::new(true)),
            Arc::new(NoopSystemCommandEffects),
        );
        // Scores and spans captured from the pre-optimization implementation.
        let cases: &[RecognitionCase] = match lang {
            Language::Ru => &[
                (
                    "альфатакуй",
                    &["to_first_lancemate", "attack"],
                    0.98,
                    (0, 1),
                ),
                ("ответ атакуй", &["to_all_lance", "attack"], 0.98, (0, 2)),
                (
                    "альфа альфа атакуйте",
                    &["to_first_lancemate", "attack"],
                    0.98,
                    (0, 3),
                ),
                ("отмена", &["cancel_order"], 1.0, (0, 1)),
                ("альфа доложи обстановку", &[], 0.0, (0, 0)),
            ],
            Language::En => &[
                (
                    "alpha attack my target",
                    &["to_first_lancemate", "attack"],
                    1.0,
                    (0, 4),
                ),
                (
                    "alpha and bravo attack my target",
                    &[
                        "to_first_lancemate",
                        "attack",
                        "to_second_lancemate",
                        "attack",
                    ],
                    1.0,
                    (0, 6),
                ),
                ("cancel order", &["cancel_order"], 1.0, (0, 2)),
                ("the weather is nice today", &[], 0.0, (0, 0)),
            ],
        };
        for &(text, ids, score, span) in cases {
            let words: Vec<String> = text.split_whitespace().map(String::from).collect();
            let analysis = raw.analyze_all(&words);
            assert_eq!(analysis.flat, raw.analyze(&words), "{text}");
            assert_eq!(analysis.compound, raw.analyze_compound(&words), "{text}");
            assert_eq!(
                analysis
                    .flat
                    .iter()
                    .map(|c| c.schema_id.as_str())
                    .collect::<Vec<_>>(),
                ids,
                "{text}"
            );
            for command in &analysis.flat {
                assert_eq!(command.confidence.to_bits(), score.to_bits(), "{text}");
                assert_eq!(command.word_span, Some(span), "{text}");
            }
            keyboard.0.lock().unwrap().clear();
            let before = counted.calls.load(Ordering::Relaxed);
            let executed = executor.execute(text).unwrap();
            assert_eq!(counted.calls.load(Ordering::Relaxed), before + 1);
            assert_eq!(
                executed
                    .iter()
                    .map(|c| c.schema_id.as_str())
                    .collect::<Vec<_>>(),
                ids,
                "{text}"
            );
            assert!(executed.iter().all(|c| c.success), "{text}");
            let expected: Vec<_> = ids
                .iter()
                .map(|id| schemas.iter().find(|s| s.id == *id).unwrap().action.clone())
                .collect();
            assert_eq!(*keyboard.0.lock().unwrap(), expected, "{text}");
        }

        let text = match lang {
            Language::Ru => "ну альфатакуй",
            Language::En => "well alpha attack my target",
        };
        let words: Vec<String> = text.split_whitespace().map(String::from).collect();
        assert!(!raw.analyze_all(&words).compound.is_empty());
        let strict = Arc::new(GatedCommandAnalyzer::new(
            counted.clone(),
            CommandExecutionGateConfig {
                enabled: true,
                long_utterance_min_words: 2,
                min_coverage_ratio: 1.0,
                max_extra_words: 0,
            },
        ));
        let expected_flat = strict.analyze_all(&words).flat;
        assert!(expected_flat.is_empty());
        keyboard.0.lock().unwrap().clear();
        let blocked_executor = ExecuteCommandUseCase::new(
            keyboard.clone(),
            strict,
            Arc::new(Sink),
            Arc::new(RwLock::new(schemas)),
            ExecuteCommandOptions::new(config.min_confidence),
            Arc::new(AtomicBool::new(true)),
            Arc::new(NoopSystemCommandEffects),
        );
        let before = counted.calls.load(Ordering::Relaxed);
        assert!(blocked_executor.execute(text).unwrap().is_empty());
        assert_eq!(counted.calls.load(Ordering::Relaxed), before + 1);
        assert!(keyboard.0.lock().unwrap().is_empty());
    }
}
