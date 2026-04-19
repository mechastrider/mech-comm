use std::sync::RwLock;

use mech_comm_application::dto::PipelineEvent;

const MAX_EVENTS: usize = 200;

#[derive(Debug)]
pub struct AppViewState {
    pub status_label: String,
    pub events: Vec<PipelineEvent>,
    pub devices: Vec<String>,
    pub selected_device: Option<usize>,
}

impl Default for AppViewState {
    fn default() -> Self {
        Self {
            status_label: "Idle".into(),
            events: Vec::new(),
            devices: Vec::new(),
            selected_device: None,
        }
    }
}

impl AppViewState {
    pub fn push_event(&mut self, event: PipelineEvent) {
        if self.events.len() >= MAX_EVENTS {
            self.events.remove(0);
        }
        self.events.push(event);
    }
}

pub type SharedViewState = RwLock<AppViewState>;
