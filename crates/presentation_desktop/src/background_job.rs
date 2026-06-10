//! Shared idle → running → done worker slot for UI-thread polling.

use std::sync::{Arc, Mutex};

#[derive(Debug)]
enum JobSlot<T> {
    Idle,
    Running,
    Done(T),
}

/// Background work with poll-on-UI-thread completion (see `ApplyJob`, `ModelScanCache`).
#[derive(Debug, Clone)]
pub struct BackgroundJob<T> {
    slot: Arc<Mutex<JobSlot<T>>>,
}

impl<T> Default for BackgroundJob<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> BackgroundJob<T> {
    pub fn new() -> Self {
        Self {
            slot: Arc::new(Mutex::new(JobSlot::Idle)),
        }
    }

    pub fn is_running(&self) -> bool {
        self.slot
            .lock()
            .is_ok_and(|g| matches!(*g, JobSlot::Running))
    }

    /// Takes a completed result and resets to idle. Returns `None` while idle or running.
    pub fn poll_done(&self) -> Option<T> {
        let mut g = self.slot.lock().ok()?;
        match std::mem::replace(&mut *g, JobSlot::Idle) {
            JobSlot::Done(value) => Some(value),
            other => {
                *g = other;
                None
            }
        }
    }

    /// Runs `work` on a worker thread when not already running. Returns whether a job was started.
    pub fn try_spawn<F>(&self, work: F) -> bool
    where
        T: Send + 'static,
        F: FnOnce() -> T + Send + 'static,
    {
        let mut g = match self.slot.lock() {
            Ok(x) => x,
            Err(_) => return false,
        };
        if matches!(*g, JobSlot::Running) {
            return false;
        }
        *g = JobSlot::Running;
        drop(g);

        let slot = Arc::clone(&self.slot);
        std::thread::spawn(move || {
            let result = work();
            if let Ok(mut g) = slot.lock() {
                *g = JobSlot::Done(result);
            }
        });
        true
    }

    #[cfg(test)]
    pub(crate) fn inject_done_for_test(&self, value: T) {
        let mut g = self.slot.lock().unwrap();
        *g = JobSlot::Done(value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn poll_done_applies_result_and_returns_idle() {
        let job = BackgroundJob::new();
        job.inject_done_for_test(42);
        assert_eq!(job.poll_done(), Some(42));
        assert!(!job.is_running());
        assert_eq!(job.poll_done(), None);
    }

    #[test]
    fn try_spawn_sets_running_until_polled() {
        let job = BackgroundJob::<()>::new();
        assert!(job.try_spawn(|| ()));
        assert!(job.is_running());
        assert!(!job.try_spawn(|| ()));
    }

    #[test]
    fn try_spawn_result_available_after_poll() {
        let job = BackgroundJob::new();
        assert!(job.try_spawn(|| "ok".to_string()));
        std::thread::sleep(std::time::Duration::from_millis(20));
        assert_eq!(job.poll_done(), Some("ok".to_string()));
    }
}
