use std::time::SystemTime;

pub trait Clock: Send + Sync {
    fn now_ms(&self) -> u64;
}

pub struct SystemClock;

impl Clock for SystemClock {
    fn now_ms(&self) -> u64 {
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeClock {
        ms: std::sync::atomic::AtomicU64,
    }

    impl FakeClock {
        fn new(ms: u64) -> Self {
            Self {
                ms: std::sync::atomic::AtomicU64::new(ms),
            }
        }
        fn advance(&self, delta: u64) {
            self.ms
                .fetch_add(delta, std::sync::atomic::Ordering::Relaxed);
        }
    }

    impl Clock for FakeClock {
        fn now_ms(&self) -> u64 {
            self.ms.load(std::sync::atomic::Ordering::Relaxed)
        }
    }

    fn assert_send<T: Send>() {}

    #[test]
    fn system_clock_returns_positive_ms() {
        let clock = SystemClock;
        assert!(clock.now_ms() > 0);
    }

    #[test]
    fn fake_clock_is_send() {
        assert_send::<FakeClock>();
    }

    #[test]
    fn fake_clock_advance() {
        let clock = FakeClock::new(1000);
        assert_eq!(clock.now_ms(), 1000);
        clock.advance(50);
        assert_eq!(clock.now_ms(), 1050);
    }
}
