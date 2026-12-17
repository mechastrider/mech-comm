//! Tauri command handlers. Each maps 1:1 to an `AppUiCommand` or a thin
//! `UiController` method. `now_secs` is computed here (server side) so the
//! frontend never supplies a clock.

use tauri::State;

use mech_comm_application::dto::{AppConfig, Language, ObsOverlayConfig, SidePanelState};
use mech_comm_application::ports::profile_repository::ProfileSummary;
use mech_comm_presentation_core::app_ui_command::AppUiCommand;
use mech_comm_presentation_core::app_view_state::EventFilter;
use mech_comm_presentation_core::command_catalog::CommandCatalogDto;
use mech_comm_presentation_core::model_download::ModelDownloadOptionDto;
use mech_comm_presentation_core::model_scan::{scan_model_suggestions, ModelSuggestions};
use mech_comm_presentation_core::snapshot_dto::UiSnapshotDto;
use serde::Serialize;

use crate::obs_server::{self, ObsServerState};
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
pub fn apply_risky_settings(state: State<'_, AppState>, draft: AppConfig) -> Result<u64, String> {
    state.controller.apply_risky_settings(draft)
}

#[tauri::command]
pub fn change_language(state: State<'_, AppState>, language: Language) {
    state
        .controller
        .handle(AppUiCommand::ChangeLanguage { language });
}

#[tauri::command]
pub fn list_model_downloads(state: State<'_, AppState>) -> Vec<ModelDownloadOptionDto> {
    state.controller.model_download_options()
}

#[tauri::command]
pub fn list_profile_summaries(state: State<'_, AppState>) -> Vec<ProfileSummary> {
    state.controller.profile_summaries()
}

#[tauri::command]
pub fn start_model_download(state: State<'_, AppState>, spec_id: String) {
    state.controller.start_model_download(&spec_id);
}

#[tauri::command]
pub fn cancel_model_download(state: State<'_, AppState>) {
    state.controller.cancel_model_download();
}

#[tauri::command]
pub fn begin_first_run_if_needed(state: State<'_, AppState>) {
    state.controller.handle(AppUiCommand::BeginFirstRunIfNeeded);
}

#[tauri::command]
pub fn complete_first_run(state: State<'_, AppState>) -> Result<(), String> {
    state.controller.complete_first_run(now_secs())
}

#[tauri::command]
pub fn dismiss_first_run(state: State<'_, AppState>) {
    state.controller.handle(AppUiCommand::DismissFirstRun);
}

#[tauri::command]
pub fn complete_onboarding_tour(state: State<'_, AppState>) {
    state
        .controller
        .handle(AppUiCommand::CompleteOnboardingTour {
            now_secs: now_secs(),
        });
}

#[tauri::command]
pub fn update_first_run_draft(state: State<'_, AppState>, draft: AppConfig) {
    state.controller.handle(AppUiCommand::UpdateFirstRunDraft {
        draft: Box::new(draft),
    });
}

#[tauri::command]
pub fn change_profile(state: State<'_, AppState>, name: String) {
    state.controller.handle(AppUiCommand::ProfileChanged {
        name,
        now_secs: now_secs(),
        log_switch: true,
    });
}

#[tauri::command]
pub fn reload_selected_profile(state: State<'_, AppState>) {
    state
        .controller
        .handle(AppUiCommand::ReloadSelectedProfile {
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

/// One-shot startup wiring (devices, profiles, persisted settings, first-run).
#[tauri::command]
pub fn refresh_initial(state: State<'_, AppState>) {
    state.controller.refresh_devices();
    state.controller.refresh_profiles();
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
    state.controller.poll_profile_job();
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

#[tauri::command]
pub fn get_command_catalog(state: State<'_, AppState>) -> Result<CommandCatalogDto, String> {
    state.controller.command_catalog()
}

/// Scan `./models` for Vosk/Sherpa folders and Silero ONNX files to populate the
/// model pickers. Runs the scan on demand (the webview calls it when a modal opens).
#[tauri::command]
pub fn list_model_suggestions() -> ModelSuggestions {
    scan_model_suggestions()
}

/// Event-log text for the clipboard, honouring the active category filter.
/// Reads the full ring buffer (the per-poll snapshot is capped) so a copy never
/// silently drops older lines.
#[tauri::command]
pub fn copy_event_log(state: State<'_, AppState>) -> String {
    state.controller.event_log_text()
}

#[derive(Debug, Clone, Serialize)]
pub struct ObsOverlayStatusDto {
    pub enabled: bool,
    pub state: String,
    pub listen_port: u16,
    pub url: String,
    pub overlay_url: String,
    pub error: Option<String>,
}

fn obs_state_label(state: ObsServerState) -> &'static str {
    match state {
        ObsServerState::Stopped => "stopped",
        ObsServerState::Running => "running",
        ObsServerState::Failed => "failed",
    }
}

#[tauri::command]
pub fn get_obs_overlay_status(state: State<'_, AppState>) -> ObsOverlayStatusDto {
    let config = state
        .controller
        .settings()
        .draft_snapshot()
        .map(|d| d.obs_overlay)
        .unwrap_or_default();

    if let Ok(guard) = state.obs_server.lock() {
        if let Some(handle) = guard.as_ref() {
            let status = obs_server::status(handle.shared().as_ref(), &config);
            return ObsOverlayStatusDto {
                enabled: config.enabled,
                state: obs_state_label(status.state).to_string(),
                listen_port: status.listen_port,
                url: status.url,
                overlay_url: status.overlay_url,
                error: status.error,
            };
        }
    }

    ObsOverlayStatusDto {
        enabled: config.enabled,
        state: "stopped".to_string(),
        listen_port: config.listen_port,
        url: format!("http://127.0.0.1:{}/dock", config.listen_port),
        overlay_url: format!("http://127.0.0.1:{}/overlay", config.listen_port),
        error: None,
    }
}

#[tauri::command]
pub fn persist_obs_overlay_config(state: State<'_, AppState>, obs_overlay: ObsOverlayConfig) {
    let Ok(mut draft) = state.controller.settings().draft_snapshot() else {
        return;
    };
    let previous = draft.obs_overlay.clone();
    draft.obs_overlay = obs_overlay.clone();
    if state
        .controller
        .settings()
        .set_draft(draft.clone())
        .is_err()
    {
        return;
    }
    if state
        .controller
        .settings()
        .apply_safe_from(&draft, now_secs())
        .is_err()
    {
        return;
    }
    {
        let mut view = state
            .controller
            .view_state()
            .write()
            .expect("view state lock");
        view.settings_draft.obs_overlay = obs_overlay.clone();
    }

    let Ok(mut guard) = state.obs_server.lock() else {
        return;
    };

    if obs_overlay.enabled {
        let needs_restart = !previous.enabled || previous.listen_port != obs_overlay.listen_port;
        if needs_restart {
            if let Some(handle) = guard.take() {
                handle.shutdown();
            }
            *guard = Some(obs_server::spawn(
                state.controller.clone(),
                obs_overlay.clone(),
            ));
        } else if let Some(handle) = guard.as_ref() {
            obs_server::update_config(handle.shared().as_ref(), obs_overlay);
        }
    } else if let Some(handle) = guard.take() {
        handle.shutdown();
    }
}

#[tauri::command]
pub fn get_app_version(app: tauri::AppHandle) -> String {
    app.package_info().version.to_string()
}

/// Open a bundled project or mod link in the system browser.
#[tauri::command]
pub fn open_external_url(url: String) -> Result<(), String> {
    if !is_allowed_external_url(&url) {
        return Err("url is not allowlisted".into());
    }
    open_url_in_browser(&url)
}

fn is_allowed_external_url(url: &str) -> bool {
    matches!(
        url,
        "https://t.me/mechastrider_apps/5" | "https://github.com/mechastrider/mech-comm"
    ) || serde_json::from_str::<Vec<ModLink>>(include_str!("../mod-links.json"))
        .is_ok_and(|links| links.iter().any(|link| link.url == url))
}

#[derive(serde::Deserialize)]
struct ModLink {
    url: String,
}

fn open_url_in_browser(url: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn()
            .map_err(|error| error.to_string())?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(url)
            .spawn()
            .map_err(|error| error.to_string())?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::is_allowed_external_url;

    #[test]
    fn allowlists_support_and_source_urls() {
        assert!(is_allowed_external_url("https://t.me/mechastrider_apps/5"));
        assert!(is_allowed_external_url(
            "https://github.com/mechastrider/mech-comm"
        ));
        assert!(!is_allowed_external_url("https://evil.example/"));
        assert!(is_allowed_external_url(
            "https://steamcommunity.com/sharedfiles/filedetails/?id=3816622758"
        ));
        assert!(!is_allowed_external_url(
            "https://steamcommunity.com/sharedfiles/filedetails/?id=1"
        ));
        assert!(!is_allowed_external_url(
            "https://github.com/mechastrider/mech-comm/issues"
        ));
    }
}

use mech_comm_application::dialogue::{Failure, Settings, Snapshot};

#[tauri::command]
pub fn relay_snapshot(state: State<'_, AppState>) -> Option<Snapshot> {
    state.controller.dialogue().map(|d| d.snapshot())
}

#[tauri::command]
pub async fn relay_configure(
    state: State<'_, AppState>,
    settings: Settings,
    token: String,
) -> Result<(), Failure> {
    let controller = state.controller.clone();
    tauri::async_runtime::spawn_blocking(move || {
        controller
            .dialogue()
            .ok_or("unavailable")?
            .configure(settings, token)
    })
    .await
    .map_err(|_| Failure::from("storage"))?
}

#[tauri::command]
pub fn relay_control(state: State<'_, AppState>, action: String) {
    if let Some(d) = state.controller.dialogue() {
        match action.as_str() {
            "resume" => d.mute(false),
            "mute" => d.mute(true),
            "check" => d.check(false),
            "refresh" => d.check(true),
            _ => {}
        }
    }
}
