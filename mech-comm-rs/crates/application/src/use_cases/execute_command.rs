use std::sync::Arc;

use mech_comm_domain::{AppResult, CommandAction, RecognizedCommand};

use crate::dto::CommandExecution;
use crate::ports::{CommandAnalyzer, KeyboardController};

pub struct ExecuteCommandUseCase {
    keyboard: Arc<dyn KeyboardController>,
    analyzer: Arc<dyn CommandAnalyzer>,
}

impl ExecuteCommandUseCase {
    pub fn new(keyboard: Arc<dyn KeyboardController>, analyzer: Arc<dyn CommandAnalyzer>) -> Self {
        Self { keyboard, analyzer }
    }

    pub fn execute(&self, text: &str) -> AppResult<Vec<CommandExecution>> {
        let words: Vec<String> = text.split_whitespace().map(String::from).collect();
        let recognized = self.analyzer.analyze(&words);
        let mut results = Vec::with_capacity(recognized.len());

        for cmd in &recognized {
            let action = self.action_for_command(cmd);
            let success = self.execute_action(&action).is_ok();
            results.push(CommandExecution {
                schema_id: cmd.schema_id.clone(),
                action,
                success,
            });
        }

        Ok(results)
    }

    fn action_for_command(&self, cmd: &RecognizedCommand) -> CommandAction {
        CommandAction::key_press(&cmd.schema_id)
    }

    fn execute_action(&self, action: &CommandAction) -> AppResult<()> {
        match action {
            CommandAction::KeyPress { key } => self.keyboard.tap(key),
            CommandAction::KeyHold { key, duration_ms } => self.keyboard.hold(key, *duration_ms),
            CommandAction::Combo { keys } => self.keyboard.combo(keys),
            CommandAction::SystemAction { .. } => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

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
    }

    impl FakeKeyboardController {
        fn new() -> Self {
            Self {
                taps: Mutex::new(Vec::new()),
            }
        }
    }

    impl KeyboardController for FakeKeyboardController {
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

    fn make_analyzer(commands: Vec<RecognizedCommand>) -> Arc<dyn CommandAnalyzer> {
        Arc::new(FakeCommandAnalyzer::new(commands))
    }

    fn make_keyboard() -> Arc<FakeKeyboardController> {
        Arc::new(FakeKeyboardController::new())
    }

    #[test]
    fn execute_command_passes_text_to_analyzer_and_calls_keyboard() {
        let fire_cmd = RecognizedCommand::new("fire", 0.95, "огонь").unwrap();
        let reload_cmd = RecognizedCommand::new("reload", 0.90, "перезарядка").unwrap();

        let analyzer = make_analyzer(vec![fire_cmd, reload_cmd]);
        let keyboard = make_keyboard();

        let uc = ExecuteCommandUseCase::new(keyboard.clone(), analyzer);
        let results = uc.execute("огонь перезарядка").unwrap();

        assert_eq!(results.len(), 2);
        assert_eq!(results[0].schema_id, "fire");
        assert_eq!(results[1].schema_id, "reload");
        assert!(results[0].success);
        assert!(results[1].success);

        let taps = keyboard.taps.lock().unwrap();
        assert_eq!(taps.len(), 2);
        assert_eq!(taps[0], "fire");
        assert_eq!(taps[1], "reload");
    }

    #[test]
    fn execute_command_returns_empty_when_no_commands_recognized() {
        let analyzer = make_analyzer(vec![]);
        let keyboard = make_keyboard();

        let uc = ExecuteCommandUseCase::new(keyboard.clone(), analyzer);
        let results = uc.execute("непонятный текст").unwrap();

        assert!(results.is_empty());
    }
}
