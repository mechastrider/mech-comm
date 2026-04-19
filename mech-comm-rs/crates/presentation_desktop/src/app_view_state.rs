use std::sync::RwLock;

use mech_comm_application::dto::PipelineEvent;

const MAX_EVENTS: usize = 200;

#[derive(Debug, Clone, PartialEq)]
pub enum PipelineStatus {
    Idle,
    Running,
    Error(String),
}

#[derive(Debug)]
pub struct AppViewState {
    pub status: PipelineStatus,
    pub events: Vec<PipelineEvent>,
    pub devices: Vec<String>,
    pub selected_device: Option<usize>,
    pub presets: Vec<String>,
    pub selected_preset: Option<String>,
}

impl Default for AppViewState {
    fn default() -> Self {
        Self {
            status: PipelineStatus::Idle,
            events: Vec::new(),
            devices: Vec::new(),
            selected_device: None,
            presets: Vec::new(),
            selected_preset: None,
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
