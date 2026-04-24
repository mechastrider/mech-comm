use mech_comm_application::ports::KeyboardController;
use mech_comm_domain::AppResult;

pub struct NoopKeyboardController;

impl KeyboardController for NoopKeyboardController {
    fn tap(&self, key: &str) -> AppResult<()> {
        tracing::info!(action = "tap", key);
        Ok(())
    }

    fn press(&self, key: &str) -> AppResult<()> {
        tracing::info!(action = "press", key);
        Ok(())
    }

    fn release(&self, key: &str) -> AppResult<()> {
        tracing::info!(action = "release", key);
        Ok(())
    }

    fn combo(&self, keys: &[String]) -> AppResult<()> {
        tracing::info!(action = "combo", keys = ?keys);
        Ok(())
    }

    fn hold(&self, key: &str, duration_ms: u64) -> AppResult<()> {
        tracing::info!(action = "hold", key, duration_ms);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tap_returns_ok() {
        let kb = NoopKeyboardController;
        assert!(kb.tap("a").is_ok());
    }

    #[test]
    fn press_returns_ok() {
        let kb = NoopKeyboardController;
        assert!(kb.press("a").is_ok());
    }

    #[test]
    fn release_returns_ok() {
        let kb = NoopKeyboardController;
        assert!(kb.release("a").is_ok());
    }

    #[test]
    fn combo_returns_ok() {
        let kb = NoopKeyboardController;
        assert!(kb.combo(&["a".into(), "b".into()]).is_ok());
    }

    #[test]
    fn hold_returns_ok() {
        let kb = NoopKeyboardController;
        assert!(kb.hold("a", 100).is_ok());
    }

    fn assert_send_sync<T: Send + Sync>() {}

    #[test]
    fn noop_is_send_sync() {
        assert_send_sync::<NoopKeyboardController>();
    }
}
