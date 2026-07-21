// Typed wrappers over the Tauri command surface (see crates/presentation_tauri/src/commands.rs).
import { invoke } from "@tauri-apps/api/core";

import type {
  AppConfig,
  CommandCatalogDto,
  EventFilter,
  ModelSuggestions,
  SidePanelState,
  UiSnapshot,
} from "./types";

export const getSnapshot = () => invoke<UiSnapshot>("get_snapshot");
export const getCommandCatalog = () =>
  invoke<CommandCatalogDto>("get_command_catalog");
export const tick = () => invoke<void>("tick");
export const refreshInitial = () => invoke<void>("refresh_initial");
export const refreshSttModelStatus = () => invoke<void>("refresh_stt_model_status");

export const startListening = () => invoke<void>("start_listening");
export const stopListening = () => invoke<void>("stop_listening");
export const toggleVoiceInput = () => invoke<void>("toggle_voice_input");

export const openAdvancedSettings = () => invoke<void>("open_advanced_settings");
export const cancelAdvancedSettings = () => invoke<void>("cancel_advanced_settings");
export const applyRiskySettings = (draft: AppConfig) =>
  invoke<number>("apply_risky_settings", { draft });

export const beginFirstRunIfNeeded = () => invoke<void>("begin_first_run_if_needed");
export const completeFirstRun = () => invoke<void>("complete_first_run");
export const dismissFirstRun = () => invoke<void>("dismiss_first_run");
export const completeOnboardingTour = () => invoke<void>("complete_onboarding_tour");
export const updateFirstRunDraft = (draft: AppConfig) =>
  invoke<void>("update_first_run_draft", { draft });

export const changeLanguage = (language: "en" | "ru") =>
  invoke<void>("change_language", { language });

export interface ModelDownloadOption {
  id: string;
  engine: string | null;
  language: string | null;
  target_name: string;
  install_path: string;
  approx_bytes: number;
  display_name: string;
  recommended: boolean;
  sherpa_mode: string | null;
}

export const listModelDownloads = () =>
  invoke<ModelDownloadOption[]>("list_model_downloads");

export interface ProfileSummary {
  id: string;
  title: string | null;
}

export const listProfileSummaries = () =>
  invoke<ProfileSummary[]>("list_profile_summaries");
export const startModelDownload = (specId: string) =>
  invoke<void>("start_model_download", { specId });
export const cancelModelDownload = () => invoke<void>("cancel_model_download");
export const changeProfile = (name: string) => invoke<void>("change_profile", { name });
export const reloadSelectedProfile = () => invoke<void>("reload_selected_profile");
export const changeDevice = (deviceId: string) =>
  invoke<void>("change_device", { deviceId });

export const persistEventLogFilter = (filter: EventFilter) =>
  invoke<void>("persist_event_log_filter", { filter });
export const reportSttIssue = (eventId: number) =>
  invoke<void>("report_stt_issue", { eventId });
export const persistSidePanelState = (sidePanel: SidePanelState) =>
  invoke<void>("persist_side_panel_state", { sidePanel });
export const dismissLastError = () => invoke<void>("dismiss_last_error");

export const copyEventLog = () => invoke<string>("copy_event_log");
export const listModelSuggestions = () =>
  invoke<ModelSuggestions>("list_model_suggestions");

export interface ObsOverlayStatus {
  enabled: boolean;
  state: string;
  listen_port: number;
  url: string;
  overlay_url: string;
  error: string | null;
}

export interface ObsOverlayConfig {
  enabled: boolean;
  listen_port: number;
  layout: string;
  density: string;
  log_mode: string;
  max_events: number;
  font_size_px: number;
}

export const getObsOverlayStatus = () =>
  invoke<ObsOverlayStatus>("get_obs_overlay_status");

export const persistObsOverlayConfig = (obsOverlay: ObsOverlayConfig) =>
  invoke<void>("persist_obs_overlay_config", { obsOverlay });

export const getAppVersion = () => invoke<string>("get_app_version");

export const openExternalUrl = (url: string) =>
  invoke<void>("open_external_url", { url });
