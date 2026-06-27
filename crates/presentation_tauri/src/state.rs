use std::sync::{Arc, Mutex};

use mech_comm_presentation_core::controller::UiController;

use crate::obs_server::ObsServerHandle;

/// Tauri-managed state: the single, framework-agnostic UI controller.
pub struct AppState {
    pub controller: Arc<UiController>,
    pub obs_server: Mutex<Option<ObsServerHandle>>,
}

impl AppState {
    pub fn new(controller: Arc<UiController>) -> Self {
        let mut obs_server = Mutex::new(None);
        if let Ok(draft) = controller.settings().draft_snapshot() {
            if draft.obs_overlay.enabled {
                *obs_server.get_mut().expect("obs server lock") = Some(crate::obs_server::spawn(
                    controller.clone(),
                    draft.obs_overlay,
                ));
            }
        }
        Self {
            controller,
            obs_server,
        }
    }
}
