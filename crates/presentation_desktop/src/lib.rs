pub mod app;
pub mod model_picker;
pub mod retro_theme;
mod ui;
pub mod window_options;

// Framework-agnostic presentation logic now lives in `mech-comm-presentation-core`.
// Re-export it at the crate root so the egui modules (and downstream `bootstrap`)
// keep referring to `crate::controller`, `crate::app_view_state`, etc. unchanged.
pub use mech_comm_presentation_core::{
    app_ui_command, app_view_state, background_job, controller, desktop_system_command_effects,
    event_log, model_scan, muted_command_cue, problem_report, recoverable_error,
};
