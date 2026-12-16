//! Tauri (webview) presentation layer for Mech-Comm.
//!
//! Replaces the egui frontend with an HTML/CSS/React UI while reusing the
//! framework-agnostic `mech-comm-presentation-core` backend unchanged. The
//! composition root builds a `UiController` exactly as before and hands it to
//! [`run`], the analogue of the old `launch_gui`.

mod commands;
mod obs_server;
mod state;

use std::sync::Arc;

use mech_comm_presentation_core::controller::UiController;
#[cfg(windows)]
use tauri::Manager;

pub use state::AppState;

#[cfg(windows)]
fn disable_browser_accelerator_keys(app: &tauri::App) {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Settings3;
    use windows_core::Interface;

    let Some(main_webview) = app.get_webview_window("main") else {
        tracing::warn!("main webview not found; browser accelerator keys remain enabled");
        return;
    };

    if let Err(error) = main_webview.with_webview(|webview| {
        let result = unsafe {
            webview
                .controller()
                .CoreWebView2()
                .and_then(|core| core.Settings())
                .and_then(|settings| settings.cast::<ICoreWebView2Settings3>())
                .and_then(|settings| settings.SetAreBrowserAcceleratorKeysEnabled(false))
        };
        if let Err(error) = result {
            tracing::warn!(%error, "failed to disable WebView2 browser accelerator keys");
        }
    }) {
        tracing::warn!(%error, "failed to access WebView2 browser settings");
    }
}

#[cfg(not(windows))]
fn disable_browser_accelerator_keys(_app: &tauri::App) {}

/// Launch the Tauri application, taking ownership of the wired controller.
///
/// Must be called from the process main thread (Tauri's event loop owns it),
/// exactly like the previous `eframe::run_native` call.
pub fn run(controller: Arc<UiController>) {
    tauri::Builder::default()
        .setup(|app| {
            disable_browser_accelerator_keys(app);
            Ok(())
        })
        .manage(AppState::new(controller.clone()))
        .invoke_handler(tauri::generate_handler![
            commands::relay_snapshot,
            commands::relay_configure,
            commands::relay_control,
            commands::start_listening,
            commands::stop_listening,
            commands::toggle_voice_input,
            commands::open_advanced_settings,
            commands::cancel_advanced_settings,
            commands::apply_risky_settings,
            commands::change_language,
            commands::list_model_downloads,
            commands::list_profile_summaries,
            commands::start_model_download,
            commands::cancel_model_download,
            commands::begin_first_run_if_needed,
            commands::complete_first_run,
            commands::dismiss_first_run,
            commands::complete_onboarding_tour,
            commands::update_first_run_draft,
            commands::change_profile,
            commands::reload_selected_profile,
            commands::change_device,
            commands::persist_event_log_filter,
            commands::report_stt_issue,
            commands::persist_side_panel_state,
            commands::dismiss_last_error,
            commands::refresh_initial,
            commands::tick,
            commands::refresh_stt_model_status,
            commands::get_snapshot,
            commands::get_command_catalog,
            commands::list_model_suggestions,
            commands::copy_event_log,
            commands::get_obs_overlay_status,
            commands::persist_obs_overlay_config,
            commands::get_app_version,
            commands::open_external_url,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Mech-Comm Tauri application")
        .run(move |_, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                if let Some(dialogue) = controller.dialogue() {
                    dialogue.shutdown();
                }
            }
        });
}
