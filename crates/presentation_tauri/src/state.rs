use std::sync::Arc;

use mech_comm_presentation_core::controller::UiController;

/// Tauri-managed state: the single, framework-agnostic UI controller.
pub struct AppState {
    pub controller: Arc<UiController>,
}

impl AppState {
    pub fn new(controller: Arc<UiController>) -> Self {
        Self { controller }
    }
}
