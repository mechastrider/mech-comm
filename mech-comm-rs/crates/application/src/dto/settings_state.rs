use serde::{Deserialize, Serialize};

/// Persisted UI state (first-run wizard, etc.).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct UiPreferences {
    #[serde(default)]
    pub first_run_completed: bool,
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
