//! Tauri command handlers. Each maps 1:1 to an `AppUiCommand` or a thin
//! `UiController` method. `now_secs` is computed here (server side) so the
//! frontend never supplies a clock.

use tauri::State;

use mech_comm_application::dto::{AppConfig, SidePanelState};
use mech_comm_presentation_core::app_ui_command::AppUiCommand;
use mech_comm_presentation_core::app_view_state::EventFilter;
use mech_comm_presentation_core::model_scan::{scan_model_suggestions, ModelSuggestions};
use mech_comm_presentation_core::snapshot_dto::UiSnapshotDto;

use crate::state::AppState;

fn now_secs() -> f64 {
    std::time::SystemTime::UNIX_EPOCH
        .elapsed()
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

#[tauri::command]
pub fn start_listening(state: State<'_, AppState>) {
    state.controller.handle(AppUiCommand::StartListening);
}

#[tauri::command]
pub fn stop_listening(state: State<'_, AppState>) {
    state.controller.handle(AppUiCommand::StopListening);
}

#[tauri::command]
pub fn toggle_voice_input(state: State<'_, AppState>) {
    state.controller.handle(AppUiCommand::ToggleVoiceInput);
}

#[tauri::command]
pub fn open_advanced_settings(state: State<'_, AppState>) {
    state.controller.handle(AppUiCommand::OpenAdvancedSettings);
}

#[tauri::command]
pub fn cancel_advanced_settings(state: State<'_, AppState>) {
    state
        .controller
        .handle(AppUiCommand::CancelAdvancedSettings);
}

#[tauri::command]
pub fn apply_risky_settings(state: State<'_, AppState>, draft: AppConfig) {
    state
        .controller
        .handle(AppUiCommand::ApplyRiskySettings { draft });
}

#[tauri::command]
pub fn begin_first_run_if_needed(state: State<'_, AppState>) {
    state.controller.handle(AppUiCommand::BeginFirstRunIfNeeded);
}

#[tauri::command]
pub fn complete_first_run(state: State<'_, AppState>, draft: AppConfig) {
    state.controller.handle(AppUiCommand::CompleteFirstRun {
        draft,
        now_secs: now_secs(),
    });
}

#[tauri::command]
pub fn close_first_run(state: State<'_, AppState>) {
    state.controller.handle(AppUiCommand::CloseFirstRun {
        now_secs: now_secs(),
    });
}

#[tauri::command]
pub fn change_preset(state: State<'_, AppState>, name: String) {
    state.controller.handle(AppUiCommand::PresetChanged {
        name,
        now_secs: now_secs(),
        log_switch: true,
    });
}

#[tauri::command]
pub fn reload_selected_preset(state: State<'_, AppState>) {
    state.controller.handle(AppUiCommand::ReloadSelectedPreset {
        now_secs: now_secs(),
    });
}

#[tauri::command]
pub fn change_device(state: State<'_, AppState>, device_id: String) {
    state.controller.handle(AppUiCommand::DeviceChanged {
        device_id,
        now_secs: now_secs(),
    });
}

#[tauri::command]
pub fn persist_event_log_filter(state: State<'_, AppState>, filter: EventFilter) {
    state
        .controller
        .handle(AppUiCommand::PersistEventLogFilter {
            filter,
            now_secs: now_secs(),
        });
}

#[tauri::command]
pub fn report_stt_issue(state: State<'_, AppState>, event_id: u64) {
    state
        .controller
        .handle(AppUiCommand::ReportSttIssue { event_id });
}

#[tauri::command]
pub fn persist_side_panel_state(state: State<'_, AppState>, side_panel: SidePanelState) {
    state
        .controller
        .handle(AppUiCommand::PersistSidePanelState {
            state: side_panel,
            now_secs: now_secs(),
        });
}

#[tauri::command]
pub fn dismiss_last_error(state: State<'_, AppState>) {
    state.controller.handle(AppUiCommand::DismissLastError);
}

/// One-shot startup wiring (devices, presets, persisted settings, first-run).
#[tauri::command]
pub fn refresh_initial(state: State<'_, AppState>) {
    state.controller.refresh_devices();
    state.controller.refresh_presets();
    state
        .controller
        .sync_view_from_persisted_settings(now_secs());
    state.controller.handle(AppUiCommand::BeginFirstRunIfNeeded);
}

/// Per-frame housekeeping the egui `update()` loop runs each frame.
#[tauri::command]
pub fn tick(state: State<'_, AppState>) {
    state.controller.tick_settings_persist(now_secs());
    state.controller.poll_apply_job();
    state.controller.refresh_metrics();
}

#[tauri::command]
pub fn refresh_stt_model_status(state: State<'_, AppState>) {
    state.controller.refresh_stt_model_status();
}

#[tauri::command]
pub fn get_snapshot(state: State<'_, AppState>) -> UiSnapshotDto {
    state.controller.snapshot_dto()
}

/// Scan `./models` for Vosk/Sherpa folders and Silero ONNX files to populate the
/// model pickers. Runs the scan on demand (the webview calls it when a modal opens).
#[tauri::command]
pub fn list_model_suggestions() -> ModelSuggestions {
    scan_model_suggestions()
}

/// Event-log text for the clipboard, honouring the active category filter.
#[tauri::command]
pub fn copy_event_log(state: State<'_, AppState>) -> String {
    let snap = state.controller.snapshot_dto();
    snap.events
        .iter()
        .filter(|e| snap.event_filter.matches_category(e.category))
        .map(|e| e.formatted.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}
