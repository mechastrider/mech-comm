// TypeScript mirrors of the serde DTOs crossing the Tauri IPC boundary.
// Kept hand-written (the surface is small); see crates/presentation_core/src/snapshot_dto.rs.

import type { Dict } from "./i18n";

export type PipelineStatus = "Idle" | "Running" | { Error: string };
export type StageStatus = "Idle" | "Ok" | { Error: string };
export type EventCategory = "Audio" | "Speech" | "Stt" | "Command" | "Error";
export type ConfigSaveState = "Idle" | "Saving" | "Saved" | { Failed: string };
export type ModelReadinessStatus =
  | "Unknown"
  | "Checking"
  | "Ready"
  | "NotInstalled"
  | "Broken";
export type SettingsApplyState =
  | "Idle"
  | "Queued"
  | "Preflighting"
  | "WarmingUp"
  | "Switching"
  | "Applied"
  | { Failed: string };

export interface SettingsApplyStatus {
  generation: number;
  state: SettingsApplyState;
}

// Externally-tagged PipelineEvent (serde `#[serde(tag = "type")]`).
// Variant names use snake_case — see crates/application/src/dto/events.rs.
export const PIPELINE_EVENT_TYPE = {
  partialText: "partial_text",
  finalText: "final_text",
  commandBlocked: "command_blocked",
} as const;

export interface PipelineEvent {
  type: string;
  [key: string]: unknown;
}

export interface StageStates {
  mic: StageStatus;
  vad: StageStatus;
  stt: StageStatus;
  input: StageStatus;
}

export interface MetricsDto {
  avg_latency_ms: number;
  command_count: number;
  error_count: number;
  dropped_chunks: number;
  audio_level: number;
}

export interface EventFilter {
  audio: boolean;
  speech: boolean;
  stt: boolean;
  command: boolean;
  error: boolean;
}

export interface LogLineDto {
  id: number;
  formatted: string;
  category: EventCategory;
  event: PipelineEvent;
}

export interface AudioDeviceDto {
  id: string;
  name: string;
  is_default: boolean;
}

export type CommandActionDto =
  | { type: "key_press"; key: string }
  | { type: "key_hold"; key: string; duration_ms: number }
  | { type: "combo"; keys: string[] }
  | { type: "system_action"; name: string };

export interface CommandCatalogSubjectDto {
  id: string;
  title: string;
  description: string | null;
  mod_name: string | null;
  phrases: string[];
  action: CommandActionDto | null;
  groups: string[];
  can_combine: boolean;
}

export interface CommandCatalogDirectiveDto {
  id: string;
  title: string;
  description: string | null;
  mod_name: string | null;
  phrases: string[];
  action: CommandActionDto;
  allowed_subject_groups: string[];
}

export type CommandCatalogEntryDto =
  | {
      kind: "leaf";
      id: string;
      title: string;
      description: string | null;
      mod_name: string | null;
      phrases: string[];
      action: CommandActionDto;
    }
  | {
      kind: "sequence";
      id: string;
      title: string;
      description: string | null;
      mod_name: string | null;
      children: CommandCatalogEntryDto[];
    }
  | {
      kind: "one_of";
      id: string;
      title: string;
      description: string | null;
      mod_name: string | null;
      children: CommandCatalogEntryDto[];
    }
  | {
      kind: "subject_directive";
      id: string;
      title: string;
      description: string | null;
      mod_name: string | null;
      max_subjects: number;
      subject_noise_words: string[];
      subjects: CommandCatalogSubjectDto[];
      directives: CommandCatalogDirectiveDto[];
    };

export interface CommandCatalogGroupDto {
  id: string;
  title: string;
  entries: CommandCatalogEntryDto[];
}

export interface CommandCatalogDto {
  profile_id: string;
  profile_title: string;
  groups: CommandCatalogGroupDto[];
}

// AppConfig is a large nested struct; it is round-tripped opaquely for now and
// only deeply typed where the settings modals need it (later phases).
export type AppConfig = Record<string, any>;

export interface ProfileLoadState {
  generation: number;
  phase: "idle" | "loading" | "preparing" | "ready" | "error";
  profile_id: string | null;
  title: string | null;
  error: string | null;
}

export function profileIsLoading(snap: UiSnapshot): boolean {
  return snap.profile_load?.phase === "loading" || snap.profile_load?.phase === "preparing";
}

export interface UiSnapshot {
  status: PipelineStatus;
  stages: StageStates;
  metrics: MetricsDto;
  events: LogLineDto[];
  event_filter: EventFilter;
  devices: AudioDeviceDto[];
  selected_device_id: string | null;
  profiles: string[];
  selected_profile: string | null;
  profile_load: ProfileLoadState;
  profile_resume_pending: boolean;
  advanced_settings_open: boolean;
  first_run_wizard_open: boolean;
  settings_draft: AppConfig;
  advanced_settings_draft: AppConfig | null;
  first_run_draft: AppConfig | null;
  config_save_state: ConfigSaveState;
  stt_model_status: ModelReadinessStatus;
  vad_model_status: ModelReadinessStatus;
  settings_apply_status: SettingsApplyStatus;
  last_error: string | null;
  dev_enabled: boolean;
  voice_input_enabled: boolean;
  apply_running: boolean;
  model_download: ModelDownload | null;
}

export interface ModelSuggestions {
  vosk_folders: string[];
  sherpa_folders: string[];
  vad_onnx: string[];
}

export type ModelDownloadPhase =
  | "connecting"
  | "downloading"
  | "extracting"
  | "done"
  | "failed";

export interface ModelDownload {
  spec_id: string;
  phase: ModelDownloadPhase;
  received: number;
  total: number | null;
  installed_path: string | null;
  error: string | null;
}

export interface SidePanelSections {
  audio: boolean;
  profiles: boolean;
  vad: boolean;
  stt: boolean;
  keyboard: boolean;
}

export interface SidePanelState {
  collapsed: boolean;
  sections: SidePanelSections;
}

// KeyInputMode serializes snake_case; egui shows these display labels.
export function keyboardModeLabel(mode: string): string {
  switch (mode) {
    case "vk":
      return "VK";
    case "scan_code":
      return "ScanCode";
    case "scan_code_with_extended":
      return "ScanCode+Extended";
    default:
      return mode;
  }
}

export type Light = "green" | "yellow" | "red" | "off";

export function statusIsRunning(s: PipelineStatus): boolean {
  return s === "Running";
}

export function statusIsIdle(s: PipelineStatus): boolean {
  return s === "Idle";
}

export function statusIsError(s: PipelineStatus): s is { Error: string } {
  return typeof s === "object" && s !== null && "Error" in s;
}

// Pipeline status: Idle -> yellow "IDLE", Running -> green "RUNNING",
// Error -> red "ERROR" (matches egui top_panel exactly). Labels/hovers come
// from the active dictionary; code must branch on statusIs*(), not on labels.
export function pipelineView(
  s: PipelineStatus,
  t: Dict,
): {
  label: string;
  light: Light;
  hover: string;
} {
  if (s === "Running")
    return { label: t.status_running, light: "green", hover: t.status_hover_running };
  if (statusIsError(s))
    return { label: t.status_error, light: "red", hover: s.Error };
  return { label: t.status_idle, light: "yellow", hover: t.status_hover_idle };
}

// Stage light: Ok -> green, Idle -> yellow, Error -> red (matches egui).
export function stageLight(s: StageStatus): Light {
  if (s === "Ok") return "green";
  if (s === "Idle") return "yellow";
  return "red"; // { Error }
}

export function stageHover(s: StageStatus, summary: string, t: Dict): string {
  if (s === "Ok") return `${summary}\n\n${t.stage_active}`;
  if (s === "Idle") return `${summary}\n\n${t.stage_idle}`;
  return `${summary}\n\n${t.stage_error_prefix}\n${(s as { Error: string }).Error}`;
}

// Event-log line CSS class, mirroring egui's event_display_color.
export function logLineClass(category: EventCategory, eventType: string): string {
  if (category === "Error") return "log-error";
  if (category === "Command")
    return eventType === PIPELINE_EVENT_TYPE.commandBlocked
      ? "log-blocked"
      : "log-cmd";
  if (category === "Stt")
    return eventType === PIPELINE_EVENT_TYPE.partialText
      ? "log-partial"
      : "log-stt";
  return "log-event"; // Audio / Speech
}
