use mech_comm_domain::AppResult;

pub trait KeyboardController: Send + Sync {
    fn tap(&self, key: &str) -> AppResult<()>;
    fn press(&self, key: &str) -> AppResult<()>;
    fn release(&self, key: &str) -> AppResult<()>;
    fn combo(&self, keys: &[String]) -> AppResult<()>;
    fn hold(&self, key: &str, duration_ms: u64) -> AppResult<()>;
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockKeyboardController;

    impl KeyboardController for MockKeyboardController {
        fn tap(&self, _key: &str) -> AppResult<()> {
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

    fn assert_send_sync<T: Send + Sync>() {}

    #[test]
    fn mock_implements_trait() {
        let kb = MockKeyboardController;
        kb.tap("a").unwrap();
        kb.press("a").unwrap();
        kb.release("a").unwrap();
        kb.combo(&["a".into(), "b".into()]).unwrap();
        kb.hold("a", 100).unwrap();
    }

    #[test]
    fn trait_is_send_sync() {
        assert_send_sync::<MockKeyboardController>();
    }
}
