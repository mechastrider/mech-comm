use serde::{Deserialize, Serialize};

fn serde_bool_true() -> bool {
    true
}

/// Event log category toggles (persisted).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct EventLogFilter {
    #[serde(default = "serde_bool_true")]
    pub audio: bool,
    #[serde(default = "serde_bool_true")]
    pub speech: bool,
    #[serde(default = "serde_bool_true")]
    pub stt: bool,
    #[serde(default = "serde_bool_true")]
    pub command: bool,
    #[serde(default = "serde_bool_true")]
    pub error: bool,
}

impl Default for EventLogFilter {
    fn default() -> Self {
        Self {
            audio: true,
            speech: true,
            stt: true,
            command: true,
            error: true,
        }
    }
}

/// Which side-panel sections are expanded (persisted).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct SidePanelSections {
    #[serde(default = "serde_bool_true")]
    pub audio: bool,
    #[serde(default = "serde_bool_true")]
    pub profiles: bool,
    #[serde(default = "serde_bool_true")]
    pub vad: bool,
    #[serde(default = "serde_bool_true")]
    pub stt: bool,
    #[serde(default = "serde_bool_true")]
    pub keyboard: bool,
}

impl Default for SidePanelSections {
    fn default() -> Self {
        Self {
            audio: true,
            profiles: true,
            vad: true,
            stt: true,
            keyboard: true,
        }
    }
}

/// Side panel collapse state (persisted).
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct SidePanelState {
    #[serde(default)]
    pub collapsed: bool,
    #[serde(default)]
    pub sections: SidePanelSections,
}

/// Persisted UI state (first-run wizard, etc.).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct UiPreferences {
    #[serde(default)]
    pub first_run_completed: bool,
    #[serde(default)]
    pub onboarding_tour_completed: bool,
    #[serde(default)]
    pub event_log_filter: EventLogFilter,
    #[serde(default)]
    pub side_panel: SidePanelState,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum ConfigSaveState {
    Idle,
    Saving,
    Saved,
    Failed(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum SettingsApplyState {
    Idle,
    Queued,
    Preflighting,
    WarmingUp,
    Switching,
    Applied,
    Failed(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SettingsApplyStatus {
    pub generation: u64,
    pub state: SettingsApplyState,
}

impl Default for SettingsApplyStatus {
    fn default() -> Self {
        Self {
            generation: 0,
            state: SettingsApplyState::Idle,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum ModelReadinessStatus {
    #[default]
    Unknown,
    Checking,
    Ready,
    NotInstalled,
    Broken,
}
