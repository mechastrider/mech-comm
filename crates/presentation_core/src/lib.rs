//! Framework-agnostic presentation logic shared by desktop UIs.
//!
//! Holds the UI controller, view state, event pipeline glue, and desktop
//! services that do not depend on any GUI framework (egui, Tauri, ...).

pub mod app_ui_command;
pub mod app_view_state;
pub mod background_job;
pub mod command_catalog;
pub mod controller;
#[cfg(test)]
mod controller_test_support;
pub mod desktop_system_command_effects;
pub mod event_log;
pub(crate) mod i18n;
pub mod model_download;
pub mod model_scan;
pub mod muted_command_cue;
pub mod obs_dock_snapshot;
pub mod problem_report;
pub mod profile_loading;
pub mod recoverable_error;
pub mod snapshot_dto;
