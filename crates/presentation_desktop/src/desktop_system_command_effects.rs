use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use mech_comm_application::ports::SystemCommandEffects;
use mech_comm_application::use_cases::StopListeningUseCase;

use crate::app_view_state::{PipelineStatus, SharedViewState};

/// Handles `disable_mechcomm`, `enable_mechcomm`, `disable_microphone` like the Python controller.
pub struct DesktopSystemCommandEffects {
    pub voice_input_enabled: Arc<AtomicBool>,
    pub stop_listening: Arc<StopListeningUseCase>,
    pub view_state: Arc<SharedViewState>,
}

impl SystemCommandEffects for DesktopSystemCommandEffects {
    fn dispatch(&self, action_name: &str) -> bool {
        match action_name {
            "disable_mechcomm" => {
                self.voice_input_enabled.store(false, Ordering::SeqCst);
                true
            }
            "enable_mechcomm" => {
                self.voice_input_enabled.store(true, Ordering::SeqCst);
                true
            }
            "disable_microphone" => {
                if let Err(e) = self.stop_listening.execute() {
                    tracing::warn!(error = %e, "stop listening from system command");
                    return false;
                }
                if let Ok(mut s) = self.view_state.write() {
                    s.status = PipelineStatus::Idle;
                    s.stages.reset_all();
                }
                true
            }
            _ => {
                tracing::warn!(action = %action_name, "unknown system action");
                false
            }
        }
    }
}
