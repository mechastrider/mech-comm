use std::sync::atomic::AtomicBool;
use std::sync::{Arc, RwLock};

use mech_comm_application::dto::PipelineEvent;
use mech_comm_application::ports::{EventSink, NoopSystemCommandEffects};
use mech_comm_application::use_cases::{ExecuteCommandOptions, ExecuteCommandUseCase};
use mech_comm_domain::{CommandAction, CommandNode, CommandSchema};

use mech_comm_infrastructure::command::{PhoneticCommandAnalyzerV3, RussianPhoneticEncoder};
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

#[test]
fn execute_with_real_analyzer_and_noop_keyboard() {
    let schemas = integration_schemas();
    let command_nodes = nodes_from_schemas(&schemas);
    let analyzer = PhoneticCommandAnalyzerV3::new(
        Arc::new(RwLock::new(command_nodes)),
        Box::new(RussianPhoneticEncoder),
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
        Box::new(RussianPhoneticEncoder),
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
        Box::new(RussianPhoneticEncoder),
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
