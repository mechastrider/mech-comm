use std::sync::{Arc, Mutex, RwLock};

use mech_comm_domain::{CommandNode, CommandSchema};
use tracing::{error, warn};

use crate::ports::{ProfileComposition, ProfileRepository, SttEngine};

/// Shared profile data: flat leaf schemas for execution lookup and command tree for compound matching.
#[derive(Clone)]
pub struct ProfileBuffers {
    pub schemas: Arc<RwLock<Vec<CommandSchema>>>,
    pub command_nodes: Arc<RwLock<Vec<CommandNode>>>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct LoadProfileOutcome {
    pub schemas_loaded: bool,
    pub nodes_loaded: bool,
    /// First load failure encountered (schemas or command tree).
    pub error: Option<String>,
}

impl LoadProfileOutcome {
    pub fn profile_ready(&self) -> bool {
        self.schemas_loaded && self.nodes_loaded
    }

    fn record_error(&mut self, err: impl ToString) {
        if self.error.is_none() {
            self.error = Some(err.to_string());
        }
    }
}

pub struct LoadProfileUseCase {
    profile_repo: Arc<dyn ProfileRepository>,
    composition: Arc<dyn ProfileComposition>,
    buffers: ProfileBuffers,
    stt: Arc<Mutex<Box<dyn SttEngine>>>,
}

impl LoadProfileUseCase {
    pub fn new(
        profile_repo: Arc<dyn ProfileRepository>,
        composition: Arc<dyn ProfileComposition>,
        buffers: ProfileBuffers,
        stt: Arc<Mutex<Box<dyn SttEngine>>>,
    ) -> Self {
        Self {
            profile_repo,
            composition,
            buffers,
            stt,
        }
    }

    pub fn list_profiles(&self) -> mech_comm_domain::AppResult<Vec<String>> {
        self.profile_repo.list_profiles()
    }

    pub fn execute(&self, name: &str) -> LoadProfileOutcome {
        let mut outcome = LoadProfileOutcome::default();

        match self.profile_repo.load_profile(name) {
            Ok(schemas) => {
                let merged = self.composition.merge_schemas(schemas);
                if let Ok(mut guard) = self.buffers.schemas.write() {
                    *guard = merged;
                }
                outcome.schemas_loaded = true;
            }
            Err(e) => {
                error!(error = %e, profile = %name, "failed to load profile");
                outcome.record_error(e);
            }
        }

        match self.profile_repo.load_profile_nodes(name) {
            Ok(nodes) => {
                let merged = self.composition.merge_nodes(nodes);
                let grammar_phrases = self.composition.grammar_phrases(&merged);
                if let Ok(mut stt) = self.stt.lock() {
                    if let Err(e) = stt.set_command_grammar_phrases(grammar_phrases) {
                        warn!(error = %e, profile = %name, "failed to update STT command grammar");
                    }
                }
                if let Ok(mut guard) = self.buffers.command_nodes.write() {
                    *guard = merged;
                }
                outcome.nodes_loaded = true;
            }
            Err(e) => {
                error!(error = %e, profile = %name, "failed to load profile command tree");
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

    struct MockProfileRepo {
        schemas: Vec<CommandSchema>,
        nodes: Vec<CommandNode>,
    }

    impl ProfileRepository for MockProfileRepo {
        fn load_profile(&self, _name: &str) -> AppResult<Vec<CommandSchema>> {
            Ok(self.schemas.clone())
        }

        fn list_profiles(&self) -> AppResult<Vec<String>> {
            Ok(vec!["test".into()])
        }

        fn save_profile(&self, _name: &str, _schemas: &[CommandSchema]) -> AppResult<()> {
            Ok(())
        }

        fn load_profile_nodes(&self, _name: &str) -> AppResult<Vec<CommandNode>> {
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

        let uc = LoadProfileUseCase::new(
            Arc::new(MockProfileRepo {
                schemas: vec![schema],
                nodes: vec![node],
            }),
            Arc::new(crate::ports::IdentityProfileComposition),
            ProfileBuffers {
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
        assert!(outcome.profile_ready());
        assert!(outcome.error.is_none());
    }

    #[test]
    fn execute_records_schema_load_failure() {
        struct FailingRepo;

        impl ProfileRepository for FailingRepo {
            fn load_profile(&self, _name: &str) -> AppResult<Vec<CommandSchema>> {
                Err(mech_comm_domain::AppError::Profile {
                    msg: "missing file".into(),
                })
            }
            fn list_profiles(&self) -> AppResult<Vec<String>> {
                Ok(vec![])
            }
            fn save_profile(&self, _name: &str, _schemas: &[CommandSchema]) -> AppResult<()> {
                Ok(())
            }
            fn load_profile_nodes(&self, _name: &str) -> AppResult<Vec<CommandNode>> {
                Err(mech_comm_domain::AppError::Profile {
                    msg: "missing tree".into(),
                })
            }
        }

        let uc = LoadProfileUseCase::new(
            Arc::new(FailingRepo),
            Arc::new(crate::ports::IdentityProfileComposition),
            ProfileBuffers {
                schemas: Arc::new(RwLock::new(vec![])),
                command_nodes: Arc::new(RwLock::new(vec![])),
            },
            Arc::new(Mutex::new(Box::new(RecordingStt {
                last_grammar: Arc::new(Mutex::new(vec![])),
            }) as Box<dyn SttEngine>)),
        );

        let outcome = uc.execute("mw5");
        assert!(!outcome.profile_ready());
        assert_eq!(
            outcome.error.as_deref(),
            Some("profile error: missing file")
        );
    }

    #[test]
    fn list_profiles_delegates_to_repository() {
        let uc = LoadProfileUseCase::new(
            Arc::new(MockProfileRepo {
                schemas: vec![],
                nodes: vec![],
            }),
            Arc::new(crate::ports::IdentityProfileComposition),
            ProfileBuffers {
                schemas: Arc::new(RwLock::new(vec![])),
                command_nodes: Arc::new(RwLock::new(vec![])),
            },
            Arc::new(Mutex::new(Box::new(RecordingStt {
                last_grammar: Arc::new(Mutex::new(vec![])),
            }) as Box<dyn SttEngine>)),
        );

        assert_eq!(uc.list_profiles().unwrap(), vec!["test".to_string()]);
    }

    #[test]
    fn profile_ready_requires_both_schema_and_node_load() {
        assert!(LoadProfileOutcome {
            schemas_loaded: true,
            nodes_loaded: true,
            error: None,
        }
        .profile_ready());
        assert!(!LoadProfileOutcome {
            schemas_loaded: true,
            nodes_loaded: false,
            error: None,
        }
        .profile_ready());
    }
}
