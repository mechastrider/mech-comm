//! Tauri (webview) presentation layer for Mech-Comm.
//!
//! Replaces the egui frontend with an HTML/CSS/React UI while reusing the
//! framework-agnostic `mech-comm-presentation-core` backend unchanged. The
//! composition root builds a `UiController` exactly as before and hands it to
//! [`run`], the analogue of the old `launch_gui`.

mod commands;
mod state;

use std::sync::Arc;

use mech_comm_presentation_core::controller::UiController;

pub use state::AppState;

/// Launch the Tauri application, taking ownership of the wired controller.
///
/// Must be called from the process main thread (Tauri's event loop owns it),
/// exactly like the previous `eframe::run_native` call.
pub fn run(controller: Arc<UiController>) {
    tauri::Builder::default()
        .manage(AppState::new(controller))
        .invoke_handler(tauri::generate_handler![
            commands::start_listening,
            commands::stop_listening,
            commands::toggle_voice_input,
            commands::open_advanced_settings,
            commands::cancel_advanced_settings,
            commands::apply_risky_settings,
            commands::begin_first_run_if_needed,
            commands::complete_first_run,
            commands::close_first_run,
            commands::change_preset,
            commands::reload_selected_preset,
            commands::change_device,
            commands::persist_event_log_filter,
            commands::report_stt_issue,
            commands::persist_side_panel_state,
            commands::dismiss_last_error,
            commands::refresh_initial,
            commands::tick,
            commands::refresh_stt_model_status,
            commands::get_snapshot,
            commands::list_model_suggestions,
            commands::copy_event_log,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Mech-Comm Tauri application");
}
