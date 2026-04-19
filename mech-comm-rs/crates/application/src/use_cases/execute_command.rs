use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use mech_comm_domain::{AppResult, CommandAction, CommandSchema};
use tracing::{info, warn};

use crate::dto::{CommandExecution, PipelineEvent};
use crate::ports::{CommandAnalyzer, EventSink, KeyboardController};

pub struct ExecuteCommandUseCase {
    keyboard: Arc<dyn KeyboardController>,
    analyzer: Arc<dyn CommandAnalyzer>,
    event_sink: Arc<dyn EventSink>,
    schemas: Arc<RwLock<Vec<CommandSchema>>>,
    min_confidence: f32,
}

impl ExecuteCommandUseCase {
    pub fn new(
        keyboard: Arc<dyn KeyboardController>,
        analyzer: Arc<dyn CommandAnalyzer>,
        event_sink: Arc<dyn EventSink>,
        schemas: Arc<RwLock<Vec<CommandSchema>>>,
        min_confidence: f32,
    ) -> Self {
        Self {
            keyboard,
            analyzer,
            event_sink,
            schemas,
            min_confidence,
        }
    }

    pub fn execute(&self, text: &str) -> AppResult<Vec<CommandExecution>> {
        let words: Vec<String> = text.split_whitespace().map(String::from).collect();
        let recognized = self.analyzer.analyze(&words);
        let schema_map = self.build_schema_map();

        let mut results = Vec::with_capacity(recognized.len());

        for cmd in &recognized {
            if cmd.confidence < self.min_confidence {
                continue;
            }

            let Some(schema) = schema_map.get(&cmd.schema_id) else {
                warn!(schema_id = %cmd.schema_id, "schema not found for recognized command");
                self.event_sink.emit(PipelineEvent::Error {
                    source: "execute_command".into(),
                    context: format!("schema not found: {}", cmd.schema_id),
                });
                continue;
            };

            let action = schema.action.clone();
            let success = self.execute_action(&action);

            if success {
                info!(schema_id = %cmd.schema_id, "command executed");
                self.event_sink.emit(PipelineEvent::CommandExecuted {
                    schema_id: cmd.schema_id.clone(),
                    action: format!("{:?}", action),
                });
            } else {
                warn!(schema_id = %cmd.schema_id, "keyboard action failed");
                self.event_sink.emit(PipelineEvent::Error {
                    source: "keyboard".into(),
                    context: format!("failed to execute action for {}", cmd.schema_id),
                });
            }

            results.push(CommandExecution {
                schema_id: cmd.schema_id.clone(),
                action,
                success,
            });
        }

        Ok(results)
    }

    fn build_schema_map(&self) -> HashMap<String, CommandSchema> {
        let schemas = self.schemas.read().unwrap();
        schemas.iter().map(|s| (s.id.clone(), s.clone())).collect()
    }

    fn execute_action(&self, action: &CommandAction) -> bool {
        match action {
            CommandAction::KeyPress { key } => self.keyboard.tap(key).is_ok(),
            CommandAction::KeyHold { key, duration_ms } => {
                self.keyboard.hold(key, *duration_ms).is_ok()
            }
            CommandAction::Combo { keys } => self.keyboard.combo(keys).is_ok(),
            CommandAction::SystemAction { name } => {
                info!(action = %name, "system action dispatched (no-op)");
                true
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mech_comm_domain::RecognizedCommand;
    use std::sync::Mutex;

    struct VecSink {
        events: Mutex<Vec<PipelineEvent>>,
    }

    impl VecSink {
        fn new() -> Self {
            Self {
                events: Mutex::new(Vec::new()),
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

    struct FakeCommandAnalyzer {
        commands: Vec<RecognizedCommand>,
    }

    impl FakeCommandAnalyzer {
        fn new(commands: Vec<RecognizedCommand>) -> Self {
            Self { commands }
        }
    }

    impl CommandAnalyzer for FakeCommandAnalyzer {
        fn analyze(&self, _words: &[String]) -> Vec<RecognizedCommand> {
            self.commands.clone()
        }
    }

    struct FakeKeyboardController {
        taps: Mutex<Vec<String>>,
        holds: Mutex<Vec<(String, u64)>>,
        combos: Mutex<Vec<Vec<String>>>,
        fail_tap_keys: Mutex<Vec<String>>,
    }

    impl FakeKeyboardController {
        fn new() -> Self {
            Self {
                taps: Mutex::new(Vec::new()),
                holds: Mutex::new(Vec::new()),
                combos: Mutex::new(Vec::new()),
                fail_tap_keys: Mutex::new(Vec::new()),
            }
        }

        fn with_failing_tap(key: &str) -> Self {
            let s = Self::new();
            s.fail_tap_keys.lock().unwrap().push(key.to_string());
            s
        }

        fn taps(&self) -> Vec<String> {
            self.taps.lock().unwrap().clone()
        }

        fn holds(&self) -> Vec<(String, u64)> {
            self.holds.lock().unwrap().clone()
        }

        fn combos(&self) -> Vec<Vec<String>> {
            self.combos.lock().unwrap().clone()
        }
    }

    impl KeyboardController for FakeKeyboardController {
        fn tap(&self, key: &str) -> AppResult<()> {
            if self
                .fail_tap_keys
                .lock()
                .unwrap()
                .contains(&key.to_string())
            {
                return Err(mech_comm_domain::AppError::Keyboard {
                    msg: "tap failed".into(),
                });
            }
            self.taps.lock().unwrap().push(key.to_string());
            Ok(())
        }
        fn press(&self, _key: &str) -> AppResult<()> {
            Ok(())
        }
        fn release(&self, _key: &str) -> AppResult<()> {
            Ok(())
        }
        fn combo(&self, keys: &[String]) -> AppResult<()> {
            self.combos.lock().unwrap().push(keys.to_vec());
            Ok(())
        }
        fn hold(&self, key: &str, duration_ms: u64) -> AppResult<()> {
            self.holds
                .lock()
                .unwrap()
                .push((key.to_string(), duration_ms));
            Ok(())
        }
    }

    fn make_analyzer(commands: Vec<RecognizedCommand>) -> Arc<dyn CommandAnalyzer> {
        Arc::new(FakeCommandAnalyzer::new(commands))
    }

    fn make_keyboard() -> Arc<FakeKeyboardController> {
        Arc::new(FakeKeyboardController::new())
    }

    fn make_sink() -> Arc<VecSink> {
        Arc::new(VecSink::new())
    }

    fn make_schemas(schemas: Vec<CommandSchema>) -> Arc<RwLock<Vec<CommandSchema>>> {
        Arc::new(RwLock::new(schemas))
    }

    fn test_schemas() -> Vec<CommandSchema> {
        vec![
            CommandSchema::new(
                "fire",
                vec!["огонь".into()],
                CommandAction::key_press("f"),
                10,
                "Fire",
            )
            .unwrap(),
            CommandSchema::new(
                "reload",
                vec!["перезарядка".into()],
                CommandAction::key_hold("r", 500).unwrap(),
                10,
                "Reload",
            )
            .unwrap(),
            CommandSchema::new(
                "combo",
                vec!["комбо".into()],
                CommandAction::combo(vec!["ctrl".into(), "c".into()]).unwrap(),
                10,
                "Combo",
            )
            .unwrap(),
            CommandSchema::new(
                "toggle",
                vec!["переключить".into()],
                CommandAction::system_action("toggle_listening").unwrap(),
                10,
                "Toggle",
            )
            .unwrap(),
        ]
    }

    fn make_uc(
        keyboard: Arc<FakeKeyboardController>,
        analyzer: Arc<dyn CommandAnalyzer>,
        schemas: Vec<CommandSchema>,
    ) -> ExecuteCommandUseCase {
        ExecuteCommandUseCase::new(keyboard, analyzer, make_sink(), make_schemas(schemas), 0.5)
    }

    fn make_uc_with_sink(
        keyboard: Arc<FakeKeyboardController>,
        analyzer: Arc<dyn CommandAnalyzer>,
        schemas: Vec<CommandSchema>,
        sink: Arc<VecSink>,
    ) -> ExecuteCommandUseCase {
        ExecuteCommandUseCase::new(keyboard, analyzer, sink, make_schemas(schemas), 0.5)
    }

    #[test]
    fn key_press_action_executed() {
        let fire = RecognizedCommand::new("fire", 0.95, "огонь").unwrap();
        let analyzer = make_analyzer(vec![fire]);
        let keyboard = make_keyboard();

        let uc = make_uc(keyboard.clone(), analyzer, test_schemas());
        let results = uc.execute("огонь").unwrap();

        assert_eq!(results.len(), 1);
        assert_eq!(results[0].schema_id, "fire");
        assert!(results[0].success);
        assert_eq!(results[0].action, CommandAction::key_press("f"));
        assert_eq!(keyboard.taps(), vec!["f"]);
    }

    #[test]
    fn key_hold_action_executed() {
        let reload = RecognizedCommand::new("reload", 0.90, "перезарядка").unwrap();
        let analyzer = make_analyzer(vec![reload]);
        let keyboard = make_keyboard();

        let uc = make_uc(keyboard.clone(), analyzer, test_schemas());
        let results = uc.execute("перезарядка").unwrap();

        assert_eq!(results.len(), 1);
        assert!(results[0].success);
        assert_eq!(
            results[0].action,
            CommandAction::KeyHold {
                key: "r".into(),
                duration_ms: 500,
            }
        );
        assert_eq!(keyboard.holds(), vec![("r".into(), 500)]);
    }

    #[test]
    fn combo_action_executed() {
        let combo = RecognizedCommand::new("combo", 0.90, "комбо").unwrap();
        let analyzer = make_analyzer(vec![combo]);
        let keyboard = make_keyboard();

        let uc = make_uc(keyboard.clone(), analyzer, test_schemas());
        let results = uc.execute("комбо").unwrap();

        assert_eq!(results.len(), 1);
        assert!(results[0].success);
        assert_eq!(
            results[0].action,
            CommandAction::Combo {
                keys: vec!["ctrl".into(), "c".into()],
            }
        );
        assert_eq!(
            keyboard.combos(),
            vec![vec!["ctrl".to_string(), "c".to_string()]]
        );
    }

    #[test]
    fn system_action_is_noop_but_success() {
        let toggle = RecognizedCommand::new("toggle", 0.90, "переключить").unwrap();
        let analyzer = make_analyzer(vec![toggle]);
        let keyboard = make_keyboard();

        let uc = make_uc(keyboard.clone(), analyzer, test_schemas());
        let results = uc.execute("переключить").unwrap();

        assert_eq!(results.len(), 1);
        assert!(results[0].success);
        assert_eq!(
            results[0].action,
            CommandAction::SystemAction {
                name: "toggle_listening".into(),
            }
        );
        assert!(keyboard.taps().is_empty());
        assert!(keyboard.holds().is_empty());
        assert!(keyboard.combos().is_empty());
    }

    #[test]
    fn empty_candidates_returns_empty() {
        let analyzer = make_analyzer(vec![]);
        let keyboard = make_keyboard();

        let uc = make_uc(keyboard.clone(), analyzer, test_schemas());
        let results = uc.execute("непонятный текст").unwrap();

        assert!(results.is_empty());
        assert!(keyboard.taps().is_empty());
    }

    #[test]
    fn one_tap_failure_does_not_prevent_next_command() {
        let fire = RecognizedCommand::new("fire", 0.95, "огонь").unwrap();
        let reload = RecognizedCommand::new("reload", 0.90, "перезарядка").unwrap();
        let analyzer = make_analyzer(vec![fire, reload]);

        let keyboard = Arc::new(FakeKeyboardController::with_failing_tap("f"));
        let sink = make_sink();

        let uc = make_uc_with_sink(keyboard.clone(), analyzer, test_schemas(), sink.clone());
        let results = uc.execute("огонь перезарядка").unwrap();

        assert_eq!(results.len(), 2);
        assert!(!results[0].success);
        assert!(results[1].success);

        let holds = keyboard.holds();
        assert_eq!(holds.len(), 1);
        assert_eq!(holds[0], ("r".into(), 500));

        let events = sink.events();
        let errors: Vec<_> = events
            .iter()
            .filter(|e| matches!(e, PipelineEvent::Error { .. }))
            .collect();
        assert_eq!(errors.len(), 1);
    }

    #[test]
    fn low_confidence_filtered_out() {
        let fire = RecognizedCommand::new("fire", 0.3, "огонь").unwrap();
        let analyzer = make_analyzer(vec![fire]);
        let keyboard = make_keyboard();

        let uc = make_uc(keyboard.clone(), analyzer, test_schemas());
        let results = uc.execute("огонь").unwrap();

        assert!(results.is_empty());
        assert!(keyboard.taps().is_empty());
    }

    #[test]
    fn command_executed_event_published() {
        let fire = RecognizedCommand::new("fire", 0.95, "огонь").unwrap();
        let analyzer = make_analyzer(vec![fire]);
        let keyboard = make_keyboard();
        let sink = make_sink();

        let uc = make_uc_with_sink(keyboard.clone(), analyzer, test_schemas(), sink.clone());
        uc.execute("огонь").unwrap();

        let events = sink.events();
        assert_eq!(events.len(), 1);
        assert_eq!(
            events[0],
            PipelineEvent::CommandExecuted {
                schema_id: "fire".into(),
                action: format!("{:?}", CommandAction::key_press("f")),
            }
        );
    }

    #[test]
    fn error_event_published_on_keyboard_failure() {
        let fire = RecognizedCommand::new("fire", 0.95, "огонь").unwrap();
        let analyzer = make_analyzer(vec![fire]);
        let keyboard = Arc::new(FakeKeyboardController::with_failing_tap("f"));
        let sink = make_sink();

        let uc = make_uc_with_sink(keyboard.clone(), analyzer, test_schemas(), sink.clone());
        let results = uc.execute("огонь").unwrap();

        assert_eq!(results.len(), 1);
        assert!(!results[0].success);

        let events = sink.events();
        assert_eq!(events.len(), 1);
        assert!(matches!(
            &events[0],
            PipelineEvent::Error { source, .. } if source == "keyboard"
        ));
    }

    #[test]
    fn unknown_schema_id_emits_error_and_skips() {
        let unknown = RecognizedCommand::new("nonexistent", 0.95, "тест").unwrap();
        let analyzer = make_analyzer(vec![unknown]);
        let keyboard = make_keyboard();
        let sink = make_sink();

        let uc = make_uc_with_sink(keyboard.clone(), analyzer, test_schemas(), sink.clone());
        let results = uc.execute("тест").unwrap();

        assert!(results.is_empty());
        let events = sink.events();
        assert_eq!(events.len(), 1);
        assert!(matches!(
            &events[0],
            PipelineEvent::Error { source, context } if source == "execute_command" && context.contains("nonexistent")
        ));
    }

    #[test]
    fn multiple_commands_all_executed() {
        let fire = RecognizedCommand::new("fire", 0.95, "огонь").unwrap();
        let reload = RecognizedCommand::new("reload", 0.90, "перезарядка").unwrap();
        let analyzer = make_analyzer(vec![fire, reload]);
        let keyboard = make_keyboard();

        let uc = make_uc(keyboard.clone(), analyzer, test_schemas());
        let results = uc.execute("огонь перезарядка").unwrap();

        assert_eq!(results.len(), 2);
        assert!(results[0].success);
        assert!(results[1].success);
        assert_eq!(keyboard.taps(), vec!["f"]);
        assert_eq!(keyboard.holds(), vec![("r".into(), 500)]);
    }
}
