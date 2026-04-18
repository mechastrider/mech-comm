use mech_comm_application::ports::KeyboardController;
use mech_comm_domain::AppResult;

pub struct LoggingKeyboardController<T: KeyboardController> {
    inner: T,
}

impl<T: KeyboardController> LoggingKeyboardController<T> {
    pub fn new(inner: T) -> Self {
        Self { inner }
    }
}

impl<T: KeyboardController + 'static> KeyboardController for LoggingKeyboardController<T> {
    fn tap(&self, key: &str) -> AppResult<()> {
        tracing::info!(action = "tap", key, "logging keyboard");
        self.inner.tap(key)
    }

    fn press(&self, key: &str) -> AppResult<()> {
        tracing::info!(action = "press", key, "logging keyboard");
        self.inner.press(key)
    }

    fn release(&self, key: &str) -> AppResult<()> {
        tracing::info!(action = "release", key, "logging keyboard");
        self.inner.release(key)
    }

    fn combo(&self, keys: &[String]) -> AppResult<()> {
        tracing::info!(action = "combo", keys = ?keys, "logging keyboard");
        self.inner.combo(keys)
    }

    fn hold(&self, key: &str, duration_ms: u64) -> AppResult<()> {
        tracing::info!(action = "hold", key, duration_ms, "logging keyboard");
        self.inner.hold(key, duration_ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    #[derive(Clone)]
    struct CountingKeyboard {
        tap_count: Arc<AtomicUsize>,
        press_count: Arc<AtomicUsize>,
        release_count: Arc<AtomicUsize>,
        combo_count: Arc<AtomicUsize>,
        hold_count: Arc<AtomicUsize>,
    }

    impl CountingKeyboard {
        fn new() -> Self {
            Self {
                tap_count: Arc::new(AtomicUsize::new(0)),
                press_count: Arc::new(AtomicUsize::new(0)),
                release_count: Arc::new(AtomicUsize::new(0)),
                combo_count: Arc::new(AtomicUsize::new(0)),
                hold_count: Arc::new(AtomicUsize::new(0)),
            }
        }
    }

    impl KeyboardController for CountingKeyboard {
        fn tap(&self, _key: &str) -> AppResult<()> {
            self.tap_count.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
        fn press(&self, _key: &str) -> AppResult<()> {
            self.press_count.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
        fn release(&self, _key: &str) -> AppResult<()> {
            self.release_count.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
        fn combo(&self, _keys: &[String]) -> AppResult<()> {
            self.combo_count.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
        fn hold(&self, _key: &str, _duration_ms: u64) -> AppResult<()> {
            self.hold_count.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
    }

    fn assert_send_sync<K: KeyboardController>() {}

    #[test]
    fn logging_delegates_tap_once() {
        let inner = CountingKeyboard::new();
        let logging = LoggingKeyboardController::new(inner.clone());
        logging.tap("a").unwrap();
        assert_eq!(inner.tap_count.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn logging_delegates_press_once() {
        let inner = CountingKeyboard::new();
        let logging = LoggingKeyboardController::new(inner.clone());
        logging.press("a").unwrap();
        assert_eq!(inner.press_count.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn logging_delegates_release_once() {
        let inner = CountingKeyboard::new();
        let logging = LoggingKeyboardController::new(inner.clone());
        logging.release("a").unwrap();
        assert_eq!(inner.release_count.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn logging_delegates_combo_once() {
        let inner = CountingKeyboard::new();
        let logging = LoggingKeyboardController::new(inner.clone());
        logging.combo(&["a".into(), "b".into()]).unwrap();
        assert_eq!(inner.combo_count.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn logging_delegates_hold_once() {
        let inner = CountingKeyboard::new();
        let logging = LoggingKeyboardController::new(inner.clone());
        logging.hold("a", 100).unwrap();
        assert_eq!(inner.hold_count.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn logging_controller_is_send_sync() {
        use crate::keyboard::NoopKeyboardController;
        assert_send_sync::<LoggingKeyboardController<NoopKeyboardController>>();
    }
}
