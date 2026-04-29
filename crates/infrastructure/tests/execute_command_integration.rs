use std::sync::atomic::AtomicBool;
use std::sync::{Arc, RwLock};

use mech_comm_application::dto::PipelineEvent;
use mech_comm_application::ports::{EventSink, NoopSystemCommandEffects};
use mech_comm_application::use_cases::{ExecuteCommandOptions, ExecuteCommandUseCase};
use mech_comm_domain::{CommandAction, CommandSchema};

use mech_comm_infrastructure::command::{PhoneticCommandAnalyzer, RussianPhoneticEncoder};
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

#[test]
fn execute_with_real_analyzer_and_noop_keyboard() {
    let schemas = integration_schemas();
    let analyzer = PhoneticCommandAnalyzer::new_flat_only(
        schemas.clone(),
        Box::new(RussianPhoneticEncoder),
        0.70,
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
    let analyzer = PhoneticCommandAnalyzer::new_flat_only(
        schemas.clone(),
        Box::new(RussianPhoneticEncoder),
        0.70,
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

    let results = uc.execute("огонь перезарядка").unwrap();
    assert_eq!(results.len(), 2);
    assert_eq!(results[0].schema_id, "fire");
    assert_eq!(results[1].schema_id, "reload");
    assert!(results[0].success);
    assert!(results[1].success);

    let events = sink.events();
    assert_eq!(events.len(), 2);
}

#[test]
fn execute_no_match_with_real_analyzer() {
    let schemas = integration_schemas();
    let analyzer = PhoneticCommandAnalyzer::new_flat_only(
        schemas.clone(),
        Box::new(RussianPhoneticEncoder),
        0.70,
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
