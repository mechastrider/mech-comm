use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc,
};

#[derive(Clone)]
pub struct EventSession {
    current: Arc<AtomicU64>,
    generation: u64,
}

impl EventSession {
    pub fn new(current: Arc<AtomicU64>, generation: u64) -> Self {
        Self {
            current,
            generation,
        }
    }
    pub fn is_current(&self) -> bool {
        self.current.load(Ordering::SeqCst) == self.generation
    }
}

use crate::dto::PipelineEvent;

pub trait EventSink: Send + Sync {
    fn emit_in_session(
        &self,
        event: PipelineEvent,
        utterance_id: Option<u64>,
        session: &EventSession,
    ) {
        if session.is_current() {
            self.emit_traced(event, utterance_id);
        }
    }

    fn emit(&self, event: PipelineEvent);

    fn emit_traced(&self, event: PipelineEvent, _utterance_id: Option<u64>) {
        self.emit(event);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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

    fn assert_send_sync<T: Send + Sync>() {}

    #[test]
    fn vec_sink_collects_events() {
        let sink = VecSink::new();
        sink.emit(PipelineEvent::AudioStopped);
        sink.emit(PipelineEvent::PartialText {
            text: "hello".into(),
        });
        let events = sink.events();
        assert_eq!(events.len(), 2);
        assert_eq!(events[0], PipelineEvent::AudioStopped);
    }

    #[test]
    fn trait_is_send_sync() {
        assert_send_sync::<VecSink>();
    }
}
