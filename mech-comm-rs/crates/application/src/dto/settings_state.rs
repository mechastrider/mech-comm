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

/// Persisted UI state (first-run wizard, etc.).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct UiPreferences {
    #[serde(default)]
    pub first_run_completed: bool,
    #[serde(default)]
    pub event_log_filter: EventLogFilter,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigSaveState {
    Idle,
    Saving,
    Saved,
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsApplyState {
    Idle,
    Preflighting,
    WarmingUp,
    Switching,
    Applied,
    Failed(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SttModelStatus {
    #[default]
    Unknown,
    Checking,
    Ready,
    NotInstalled,
    Broken,
}
