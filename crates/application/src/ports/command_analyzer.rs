use mech_comm_domain::{AppResult, CommandNode, CompoundRecognizedCommand, RecognizedCommand};

pub trait PreparedCommandIndex: Send {
    fn activate(self: Box<Self>);
}

impl PreparedCommandIndex for () {
    fn activate(self: Box<Self>) {}
}

/// Both analyzer views, before the executor removes overlapping flat commands.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct CommandAnalysis {
    pub compound: Vec<CompoundRecognizedCommand>,
    pub flat: Vec<RecognizedCommand>,
}

pub trait CommandAnalyzer: Send + Sync {
    fn prepare_profile(&self, _nodes: &[CommandNode]) -> AppResult<Box<dyn PreparedCommandIndex>> {
        Ok(Box::new(()))
    }

    fn analyze(&self, words: &[String]) -> Vec<RecognizedCommand>;

    fn analyze_compound(&self, _words: &[String]) -> Vec<CompoundRecognizedCommand> {
        Vec::new()
    }

    /// Analyze once when supported; legacy adapters retain compound-then-flat order.
    fn analyze_all(&self, words: &[String]) -> CommandAnalysis {
        let compound = self.analyze_compound(words);
        let flat = self.analyze(words);
        CommandAnalysis { compound, flat }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockCommandAnalyzer;

    impl CommandAnalyzer for MockCommandAnalyzer {
        fn analyze(&self, _words: &[String]) -> Vec<RecognizedCommand> {
            vec![]
        }
    }

    fn assert_send_sync<T: Send + Sync>() {}

    #[test]
    fn mock_implements_trait() {
        let analyzer = MockCommandAnalyzer;
        let result = analyzer.analyze(&["test".into()]);
        assert!(result.is_empty());
    }

    #[test]
    fn trait_is_send_sync() {
        assert_send_sync::<MockCommandAnalyzer>();
    }

    #[test]
    fn combined_default_preserves_legacy_call_order() {
        struct Legacy(std::sync::Mutex<Vec<&'static str>>);
        impl CommandAnalyzer for Legacy {
            fn analyze(&self, _: &[String]) -> Vec<RecognizedCommand> {
                self.0.lock().unwrap().push("flat");
                vec![RecognizedCommand::new("flat", 0.9, "fire").unwrap()]
            }
            fn analyze_compound(&self, _: &[String]) -> Vec<CompoundRecognizedCommand> {
                self.0.lock().unwrap().push("compound");
                Vec::new()
            }
        }
        let legacy = Legacy(std::sync::Mutex::new(Vec::new()));
        let output = legacy.analyze_all(&["fire".into()]);
        assert_eq!(*legacy.0.lock().unwrap(), vec!["compound", "flat"]);
        assert_eq!(output.flat[0].schema_id, "flat");
        assert!(output.compound.is_empty());
    }
}
