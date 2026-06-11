use std::sync::{Arc, Mutex, RwLock};

use mech_comm_domain::{CommandNode, CommandSchema};
use tracing::{error, warn};

use crate::ports::{PresetComposition, PresetRepository, SttEngine};

/// Shared preset data: flat leaf schemas for execution lookup and command tree for compound matching.
#[derive(Clone)]
pub struct PresetBuffers {
    pub schemas: Arc<RwLock<Vec<CommandSchema>>>,
    pub command_nodes: Arc<RwLock<Vec<CommandNode>>>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct LoadPresetOutcome {
    pub schemas_loaded: bool,
    pub nodes_loaded: bool,
    /// First load failure encountered (schemas or command tree).
    pub error: Option<String>,
}

impl LoadPresetOutcome {
    pub fn preset_ready(&self) -> bool {
        self.schemas_loaded && self.nodes_loaded
    }

    fn record_error(&mut self, err: impl ToString) {
        if self.error.is_none() {
            self.error = Some(err.to_string());
        }
    }
}

pub struct LoadPresetUseCase {
    preset_repo: Arc<dyn PresetRepository>,
    composition: Arc<dyn PresetComposition>,
    buffers: PresetBuffers,
    stt: Arc<Mutex<Box<dyn SttEngine>>>,
}

impl LoadPresetUseCase {
    pub fn new(
        preset_repo: Arc<dyn PresetRepository>,
        composition: Arc<dyn PresetComposition>,
        buffers: PresetBuffers,
        stt: Arc<Mutex<Box<dyn SttEngine>>>,
    ) -> Self {
        Self {
            preset_repo,
            composition,
            buffers,
            stt,
        }
    }

    pub fn list_presets(&self) -> mech_comm_domain::AppResult<Vec<String>> {
        self.preset_repo.list_presets()
    }

    pub fn execute(&self, name: &str) -> LoadPresetOutcome {
        let mut outcome = LoadPresetOutcome::default();

        match self.preset_repo.load_preset(name) {
            Ok(schemas) => {
                let merged = self.composition.merge_schemas(schemas);
                if let Ok(mut guard) = self.buffers.schemas.write() {
                    *guard = merged;
                }
                outcome.schemas_loaded = true;
            }
            Err(e) => {
                error!(error = %e, preset = %name, "failed to load preset");
                outcome.record_error(e);
            }
        }

        match self.preset_repo.load_preset_nodes(name) {
            Ok(nodes) => {
                let merged = self.composition.merge_nodes(nodes);
                let grammar_phrases = self.composition.grammar_phrases(&merged);
                if let Ok(mut stt) = self.stt.lock() {
                    if let Err(e) = stt.set_command_grammar_phrases(grammar_phrases) {
                        warn!(error = %e, preset = %name, "failed to update STT command grammar");
                    }
                }
                if let Ok(mut guard) = self.buffers.command_nodes.write() {
                    *guard = merged;
                }
                outcome.nodes_loaded = true;
            }
            Err(e) => {
                error!(error = %e, preset = %name, "failed to load preset command tree");
                outcome.record_error(e);
                if let Ok(mut guard) = self.buffers.command_nodes.write() {
                    guard.clear();
                }
            }
        }

        outcome
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mech_comm_domain::{AppResult, CommandAction, RecognitionResult};

    struct MockPresetRepo {
        schemas: Vec<CommandSchema>,
        nodes: Vec<CommandNode>,
    }

    impl PresetRepository for MockPresetRepo {
        fn load_preset(&self, _name: &str) -> AppResult<Vec<CommandSchema>> {
            Ok(self.schemas.clone())
        }

        fn list_presets(&self) -> AppResult<Vec<String>> {
            Ok(vec!["test".into()])
        }

        fn save_preset(&self, _name: &str, _schemas: &[CommandSchema]) -> AppResult<()> {
            Ok(())
        }

        fn load_preset_nodes(&self, _name: &str) -> AppResult<Vec<CommandNode>> {
            Ok(self.nodes.clone())
        }
    }

    struct RecordingStt {
        last_grammar: Arc<Mutex<Vec<String>>>,
    }

    impl SttEngine for RecordingStt {
        fn start_streaming(
            &mut self,
            _on_result: Box<dyn FnMut(RecognitionResult) + Send + 'static>,
        ) -> AppResult<()> {
            Ok(())
        }

        fn process_audio(&mut self, _chunk: mech_comm_domain::AudioChunk) -> AppResult<()> {
            Ok(())
        }

        fn finalize_utterance(&mut self) -> AppResult<()> {
            Ok(())
        }

        fn stop_streaming(&mut self) -> AppResult<()> {
            Ok(())
        }

        fn is_streaming(&self) -> bool {
            false
        }

        fn set_command_grammar_phrases(&mut self, phrases: Vec<String>) -> AppResult<()> {
            *self.last_grammar.lock().unwrap() = phrases;
            Ok(())
        }
    }

    #[test]
    fn loads_merged_buffers_and_updates_stt_grammar() {
        let schema = CommandSchema::new(
            "fire",
            vec!["огонь".into()],
            CommandAction::key_press("f"),
            1,
            "",
        )
        .unwrap();
        let node = CommandNode::leaf(
            "fire",
            vec!["огонь".into()],
            CommandAction::key_press("f"),
            1,
            "",
        )
        .unwrap();

        let schemas = Arc::new(RwLock::new(vec![]));
        let command_nodes = Arc::new(RwLock::new(vec![]));
        let last_grammar = Arc::new(Mutex::new(Vec::<String>::new()));
        let stt = Arc::new(Mutex::new(Box::new(RecordingStt {
            last_grammar: last_grammar.clone(),
        }) as Box<dyn SttEngine>));

        let uc = LoadPresetUseCase::new(
            Arc::new(MockPresetRepo {
                schemas: vec![schema],
                nodes: vec![node],
            }),
            Arc::new(crate::ports::IdentityPresetComposition),
            PresetBuffers {
                schemas: schemas.clone(),
                command_nodes: command_nodes.clone(),
            },
            stt.clone(),
        );

        let outcome = uc.execute("test");
        assert!(outcome.schemas_loaded);
        assert!(outcome.nodes_loaded);
        assert_eq!(schemas.read().unwrap().len(), 1);
        assert_eq!(command_nodes.read().unwrap().len(), 1);
        assert_eq!(*last_grammar.lock().unwrap(), vec!["огонь".to_string()]);
        assert!(outcome.preset_ready());
        assert!(outcome.error.is_none());
    }

    #[test]
    fn execute_records_schema_load_failure() {
        struct FailingRepo;

        impl PresetRepository for FailingRepo {
            fn load_preset(&self, _name: &str) -> AppResult<Vec<CommandSchema>> {
                Err(mech_comm_domain::AppError::Preset {
                    msg: "missing file".into(),
                })
            }
            fn list_presets(&self) -> AppResult<Vec<String>> {
                Ok(vec![])
            }
            fn save_preset(&self, _name: &str, _schemas: &[CommandSchema]) -> AppResult<()> {
                Ok(())
            }
            fn load_preset_nodes(&self, _name: &str) -> AppResult<Vec<CommandNode>> {
                Err(mech_comm_domain::AppError::Preset {
                    msg: "missing tree".into(),
                })
            }
        }

        let uc = LoadPresetUseCase::new(
            Arc::new(FailingRepo),
            Arc::new(crate::ports::IdentityPresetComposition),
            PresetBuffers {
                schemas: Arc::new(RwLock::new(vec![])),
                command_nodes: Arc::new(RwLock::new(vec![])),
            },
            Arc::new(Mutex::new(Box::new(RecordingStt {
                last_grammar: Arc::new(Mutex::new(vec![])),
            }) as Box<dyn SttEngine>)),
        );

        let outcome = uc.execute("mw5");
        assert!(!outcome.preset_ready());
        assert_eq!(outcome.error.as_deref(), Some("preset error: missing file"));
    }

    #[test]
    fn list_presets_delegates_to_repository() {
        let uc = LoadPresetUseCase::new(
            Arc::new(MockPresetRepo {
                schemas: vec![],
                nodes: vec![],
            }),
            Arc::new(crate::ports::IdentityPresetComposition),
            PresetBuffers {
                schemas: Arc::new(RwLock::new(vec![])),
                command_nodes: Arc::new(RwLock::new(vec![])),
            },
            Arc::new(Mutex::new(Box::new(RecordingStt {
                last_grammar: Arc::new(Mutex::new(vec![])),
            }) as Box<dyn SttEngine>)),
        );

        assert_eq!(uc.list_presets().unwrap(), vec!["test".to_string()]);
    }

    #[test]
    fn preset_ready_requires_both_schema_and_node_load() {
        assert!(LoadPresetOutcome {
            schemas_loaded: true,
            nodes_loaded: true,
            error: None,
        }
        .preset_ready());
        assert!(!LoadPresetOutcome {
            schemas_loaded: true,
            nodes_loaded: false,
            error: None,
        }
        .preset_ready());
    }
}
