use mech_comm_domain::{AppResult, CommandNode, CompoundRecognizedCommand, RecognizedCommand};

pub trait PreparedCommandIndex: Send {
    fn activate(self: Box<Self>);
}

impl PreparedCommandIndex for () {
    fn activate(self: Box<Self>) {}
}

pub trait CommandAnalyzer: Send + Sync {
    fn prepare_profile(&self, _nodes: &[CommandNode]) -> AppResult<Box<dyn PreparedCommandIndex>> {
        Ok(Box::new(()))
    }

    fn analyze(&self, words: &[String]) -> Vec<RecognizedCommand>;

    fn analyze_compound(&self, _words: &[String]) -> Vec<CompoundRecognizedCommand> {
        Vec::new()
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
}
