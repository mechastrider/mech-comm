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

#[derive(Debug, Clone, PartialEq)]
pub struct LoadedProfileSnapshot {
    pub name: String,
    pub title: Option<String>,
    pub command_nodes: Vec<CommandNode>,
}

pub struct PreparedProfile {
    schemas: Vec<CommandSchema>,
    pub snapshot: LoadedProfileSnapshot,
    grammar_phrases: Vec<String>,
}

impl LoadProfileOutcome {
    pub fn profile_ready(&self) -> bool {
        self.schemas_loaded && self.nodes_loaded
    }
}

pub struct LoadProfileUseCase {
    profile_repo: Arc<dyn ProfileRepository>,
    composition: Arc<dyn ProfileComposition>,
    buffers: ProfileBuffers,
    stt: Arc<Mutex<Box<dyn SttEngine>>>,
    loaded_profile: RwLock<Option<LoadedProfileSnapshot>>,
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
            loaded_profile: RwLock::new(None),
        }
    }

    pub fn list_profiles(&self) -> mech_comm_domain::AppResult<Vec<String>> {
        self.profile_repo.list_profiles()
    }

    pub fn profile_summaries(
        &self,
    ) -> mech_comm_domain::AppResult<Vec<crate::ports::profile_repository::ProfileSummary>> {
        self.profile_repo.profile_summaries()
    }

    pub fn prepare(&self, name: &str) -> mech_comm_domain::AppResult<PreparedProfile> {
        let schemas = self
            .composition
            .merge_schemas(self.profile_repo.load_profile(name)?);
        let definition = self.profile_repo.load_profile_definition(name)?;
        let nodes = self.composition.merge_nodes(definition.commands);
        let grammar_phrases = self.composition.grammar_phrases(&nodes);
        Ok(PreparedProfile {
            schemas,
            snapshot: LoadedProfileSnapshot {
                name: name.into(),
                title: definition.title,
                command_nodes: nodes,
            },
            grammar_phrases,
        })
    }

    pub fn commit(&self, prepared: PreparedProfile) -> mech_comm_domain::AppResult<()> {
        let lock_error = |_| mech_comm_domain::AppError::Other {
            message: "profile buffer lock poisoned".into(),
        };
        let mut schemas = self.buffers.schemas.write().map_err(lock_error)?;
        let mut nodes =
            self.buffers
                .command_nodes
                .write()
                .map_err(|_| mech_comm_domain::AppError::Other {
                    message: "profile tree lock poisoned".into(),
                })?;
        let mut snapshot =
            self.loaded_profile
                .write()
                .map_err(|_| mech_comm_domain::AppError::Other {
                    message: "profile snapshot lock poisoned".into(),
                })?;
        if let Ok(mut stt) = self.stt.lock() {
            if let Err(e) = stt.set_command_grammar_phrases(prepared.grammar_phrases) {
                warn!(error = %e, "failed to update STT command grammar");
            }
        }
        *schemas = prepared.schemas;
        *nodes = prepared.snapshot.command_nodes.clone();
        *snapshot = Some(prepared.snapshot);
        Ok(())
    }

    pub fn execute(&self, name: &str) -> LoadProfileOutcome {
        match self
            .prepare(name)
            .and_then(|prepared| self.commit(prepared))
        {
            Ok(()) => LoadProfileOutcome {
                schemas_loaded: true,
                nodes_loaded: true,
                error: None,
            },
            Err(e) => {
                error!(error = %e, profile = %name, "failed to load profile");
                LoadProfileOutcome {
                    error: Some(e.to_string()),
                    ..Default::default()
                }
            }
        }
    }

    pub fn loaded_profile_snapshot(&self) -> Option<LoadedProfileSnapshot> {
        self.loaded_profile
            .read()
            .unwrap_or_else(|error| error.into_inner())
            .clone()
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
    fn caches_last_successfully_loaded_profile_definition() {
        struct TitledRepo;

        impl ProfileRepository for TitledRepo {
            fn load_profile(&self, name: &str) -> AppResult<Vec<CommandSchema>> {
                Ok(vec![CommandSchema::new(
                    name,
                    vec!["огонь".into()],
                    CommandAction::key_press("f"),
                    1,
                    "",
                )
                .unwrap()])
            }

            fn list_profiles(&self) -> AppResult<Vec<String>> {
                Ok(vec!["titled".into()])
            }

            fn save_profile(&self, _name: &str, _schemas: &[CommandSchema]) -> AppResult<()> {
                Ok(())
            }

            fn load_profile_definition(
                &self,
                name: &str,
            ) -> AppResult<crate::ports::ProfileDefinition> {
                if name == "broken" {
                    return Err(mech_comm_domain::AppError::Other {
                        message: "tree load failed after schemas succeeded".into(),
                    });
                }
                Ok(crate::ports::ProfileDefinition {
                    title: Some(format!("Profile {name}")),
                    commands: vec![CommandNode::leaf(
                        name,
                        vec!["огонь".into()],
                        CommandAction::key_press("f"),
                        1,
                        "",
                    )
                    .unwrap()],
                })
            }
        }

        let uc = LoadProfileUseCase::new(
            Arc::new(TitledRepo),
            Arc::new(crate::ports::IdentityProfileComposition),
            ProfileBuffers {
                schemas: Arc::new(RwLock::new(vec![])),
                command_nodes: Arc::new(RwLock::new(vec![])),
            },
            Arc::new(Mutex::new(Box::new(RecordingStt {
                last_grammar: Arc::new(Mutex::new(vec![])),
            }) as Box<dyn SttEngine>)),
        );

        assert!(uc.execute("titled").profile_ready());
        let loaded = uc.loaded_profile_snapshot().unwrap();
        assert_eq!(loaded.name, "titled");
        assert_eq!(loaded.title.as_deref(), Some("Profile titled"));
        assert_eq!(loaded.command_nodes.len(), 1);

        assert!(uc.execute("second").profile_ready());
        let reloaded = uc.loaded_profile_snapshot().unwrap();
        assert_eq!(reloaded.name, "second");
        assert_eq!(reloaded.title.as_deref(), Some("Profile second"));
        assert_eq!(reloaded.command_nodes[0].id(), "second");

        assert!(!uc.execute("broken").profile_ready());
        assert_eq!(uc.loaded_profile_snapshot().unwrap(), reloaded);
        assert_eq!(uc.buffers.schemas.read().unwrap()[0].id, "second");
        assert_eq!(uc.buffers.command_nodes.read().unwrap()[0].id(), "second");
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
