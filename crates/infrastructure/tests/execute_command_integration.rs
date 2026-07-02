use std::sync::atomic::AtomicBool;
use std::sync::{Arc, RwLock};

use mech_comm_application::dto::{Language, LanguageHandle, PipelineEvent};
use mech_comm_application::ports::{
    EventSink, KeyboardController, NoopSystemCommandEffects, ProfileRepository,
};
use mech_comm_application::use_cases::{ExecuteCommandOptions, ExecuteCommandUseCase};
use mech_comm_domain::{AppResult, CommandAction, CommandNode, CommandSchema};

use mech_comm_infrastructure::command::{JsonProfileRepository, PhoneticCommandAnalyzerV3};
use mech_comm_infrastructure::keyboard::NoopKeyboardController;

struct VecSink {
    events: std::sync::Mutex<Vec<PipelineEvent>>,
}

impl VecSink {
    fn new() -> Self {
        Self {
            events: std::sync::Mutex::new(Vec::new()),
        }
    }
    fn events(&self) -> Vec<PipelineEvent> {
        self.events.lock().unwrap().clone()
    }
}

impl EventSink for VecSink {
    fn emit(&self, event: PipelineEvent) {
        self.events.lock().unwrap().push(event);
    }
}

fn integration_schemas() -> Vec<CommandSchema> {
    vec![
        CommandSchema::new(
            "fire",
            vec!["огонь".into(), "стрелять".into()],
            CommandAction::key_press("f"),
            10,
            "Fire weapon",
        )
        .unwrap(),
        CommandSchema::new(
            "reload",
            vec!["перезарядка".into()],
            CommandAction::key_press("r"),
            10,
            "Reload weapon",
        )
        .unwrap(),
    ]
}

#[derive(Default)]
struct RecordingKeyboard {
    taps: std::sync::Mutex<Vec<String>>,
}

impl RecordingKeyboard {
    fn taps(&self) -> Vec<String> {
        self.taps.lock().unwrap().clone()
    }
}

impl KeyboardController for RecordingKeyboard {
    fn tap(&self, key: &str) -> AppResult<()> {
        self.taps.lock().unwrap().push(key.to_string());
        Ok(())
    }

    fn press(&self, _key: &str) -> AppResult<()> {
        Ok(())
    }

    fn release(&self, _key: &str) -> AppResult<()> {
        Ok(())
    }

    fn combo(&self, _keys: &[String]) -> AppResult<()> {
        Ok(())
    }

    fn hold(&self, _key: &str, _duration_ms: u64) -> AppResult<()> {
        Ok(())
    }
}

fn nodes_from_schemas(schemas: &[CommandSchema]) -> Vec<CommandNode> {
    schemas
        .iter()
        .map(|schema| {
            CommandNode::leaf(
                schema.id.clone(),
                schema.phrase_variations.clone(),
                schema.action.clone(),
                schema.priority,
                schema.description.clone(),
            )
            .expect("valid test schema should convert to leaf node")
        })
        .collect()
}

fn profiles_dir() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .unwrap()
        .join("profiles")
}

#[test]
fn execute_with_real_analyzer_and_noop_keyboard() {
    let schemas = integration_schemas();
    let command_nodes = nodes_from_schemas(&schemas);
    let analyzer = PhoneticCommandAnalyzerV3::new(
        Arc::new(RwLock::new(command_nodes)),
        LanguageHandle::new(Language::Ru),
        4,
        0.70,
        8,
        5,
        3,
    );
    let keyboard = NoopKeyboardController;
    let sink = Arc::new(VecSink::new());

    let uc = ExecuteCommandUseCase::new(
        Arc::new(keyboard),
        Arc::new(analyzer),
        sink.clone(),
        Arc::new(RwLock::new(schemas)),
        ExecuteCommandOptions::default(),
        Arc::new(AtomicBool::new(true)),
        Arc::new(NoopSystemCommandEffects),
    );

    let results = uc.execute("огонь").unwrap();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].schema_id, "fire");
    assert!(results[0].success);

    let events = sink.events();
    assert_eq!(events.len(), 1);
    assert!(matches!(
        &events[0],
        PipelineEvent::CommandExecuted { schema_id, .. } if schema_id == "fire"
    ));
}

#[test]
fn execute_multiple_commands_with_real_analyzer() {
    let schemas = integration_schemas();
    let command_nodes = nodes_from_schemas(&schemas);
    let analyzer = PhoneticCommandAnalyzerV3::new(
        Arc::new(RwLock::new(command_nodes)),
        LanguageHandle::new(Language::Ru),
        4,
        0.70,
        8,
        5,
        3,
    );
    let keyboard = NoopKeyboardController;
    let sink = Arc::new(VecSink::new());

    let uc = ExecuteCommandUseCase::new(
        Arc::new(keyboard),
        Arc::new(analyzer),
        sink.clone(),
        Arc::new(RwLock::new(schemas)),
        ExecuteCommandOptions::default(),
        Arc::new(AtomicBool::new(true)),
        Arc::new(NoopSystemCommandEffects),
    );

    let first = uc.execute("огонь").unwrap();
    let second = uc.execute("перезарядка").unwrap();
    assert_eq!(first.len(), 1);
    assert_eq!(second.len(), 1);
    assert_eq!(first[0].schema_id, "fire");
    assert_eq!(second[0].schema_id, "reload");
    assert!(first[0].success);
    assert!(second[0].success);

    let events = sink.events();
    assert_eq!(events.len(), 2);
}

#[test]
fn execute_no_match_with_real_analyzer() {
    let schemas = integration_schemas();
    let command_nodes = nodes_from_schemas(&schemas);
    let analyzer = PhoneticCommandAnalyzerV3::new(
        Arc::new(RwLock::new(command_nodes)),
        LanguageHandle::new(Language::Ru),
        4,
        0.70,
        8,
        5,
        3,
    );
    let keyboard = NoopKeyboardController;
    let sink = Arc::new(VecSink::new());

    let uc = ExecuteCommandUseCase::new(
        Arc::new(keyboard),
        Arc::new(analyzer),
        sink.clone(),
        Arc::new(RwLock::new(schemas)),
        ExecuteCommandOptions::default(),
        Arc::new(AtomicBool::new(true)),
        Arc::new(NoopSystemCommandEffects),
    );

    let results = uc.execute("привет мир").unwrap();
    assert!(results.is_empty());
    assert!(sink.events().is_empty());
}

#[test]
fn execute_multi_subject_order_with_real_analyzer() {
    let repo = JsonProfileRepository::new(profiles_dir());
    let schemas = repo.load_profile("mw5mercs.default").unwrap();
    let command_nodes = repo.load_profile_nodes("mw5mercs.default").unwrap();
    let analyzer = PhoneticCommandAnalyzerV3::new(
        Arc::new(RwLock::new(command_nodes)),
        LanguageHandle::new(Language::Ru),
        8,
        0.70,
        8,
        5,
        3,
    );
    let keyboard = Arc::new(RecordingKeyboard::default());
    let sink = Arc::new(VecSink::new());

    let uc = ExecuteCommandUseCase::new(
        keyboard.clone(),
        Arc::new(analyzer),
        sink,
        Arc::new(RwLock::new(schemas)),
        ExecuteCommandOptions::default(),
        Arc::new(AtomicBool::new(true)),
        Arc::new(NoopSystemCommandEffects),
    );

    let results = uc.execute("альфа чарли атакуйте").unwrap();

    assert_eq!(results.len(), 4);
    assert_eq!(keyboard.taps(), vec!["f2", "f1", "f4", "f1"]);
}

#[test]
fn execute_bravo_follow_me_does_not_trigger_tank_command() {
    let repo = JsonProfileRepository::new(profiles_dir());
    let schemas = repo.load_profile("mw5mercs.default").unwrap();
    let command_nodes = repo.load_profile_nodes("mw5mercs.default").unwrap();
    let analyzer = PhoneticCommandAnalyzerV3::new(
        Arc::new(RwLock::new(command_nodes)),
        LanguageHandle::new(Language::Ru),
        8,
        0.70,
        8,
        5,
        3,
    );
    let keyboard = Arc::new(RecordingKeyboard::default());
    let sink = Arc::new(VecSink::new());

    let uc = ExecuteCommandUseCase::new(
        keyboard.clone(),
        Arc::new(analyzer),
        sink,
        Arc::new(RwLock::new(schemas)),
        ExecuteCommandOptions::default(),
        Arc::new(AtomicBool::new(true)),
        Arc::new(NoopSystemCommandEffects),
    );

    let results = uc.execute("браво за мной").unwrap();

    assert_eq!(results.len(), 2);
    assert_eq!(keyboard.taps(), vec!["f3", "f2"]);
}
