/// User-facing recoverable failures surfaced in the dismissible error banner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecoverableError {
    ProfileLoad { name: String, detail: String },
    ProfilePersist(String),
    DeviceChange(String),
    DevicePersist(String),
    ApplySettings(String),
    ApplyBusy,
    StartPipeline(String),
    CommandExecution { text: String, detail: String },
    PersistSettings(String),
    EventFilterPersist(String),
    SidePanelPersist(String),
    ProblemReport(String),
}

impl RecoverableError {
    pub fn user_message(&self) -> String {
        match self {
            Self::ProfileLoad { name, detail } => {
                format!("Failed to load profile \"{name}\": {detail}")
            }
            Self::ProfilePersist(detail) => format!("Failed to save profile selection: {detail}"),
            Self::DeviceChange(detail) => format!("Failed to change audio device: {detail}"),
            Self::DevicePersist(detail) => format!("Failed to save device selection: {detail}"),
            Self::ApplySettings(detail) => format!("Failed to apply settings: {detail}"),
            Self::ApplyBusy => {
                "Settings are already being applied; wait for the current operation to finish"
                    .into()
            }
            Self::StartPipeline(detail) => format!("Failed to start pipeline: {detail}"),
            Self::CommandExecution { text, detail } => {
                format!("Command execution failed for \"{text}\": {detail}")
            }
            Self::PersistSettings(detail) => format!("Failed to save settings: {detail}"),
            Self::EventFilterPersist(detail) => {
                format!("Failed to save event log filter: {detail}")
            }
            Self::SidePanelPersist(detail) => format!("Failed to save side panel state: {detail}"),
            Self::ProblemReport(detail) => format!("Failed to save STT problem report: {detail}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_load_message_includes_name_and_detail() {
        let err = RecoverableError::ProfileLoad {
            name: "mw5".into(),
            detail: "file not found".into(),
        };
        assert_eq!(
            err.user_message(),
            "Failed to load profile \"mw5\": file not found"
        );
    }

    #[test]
    fn command_execution_message_includes_recognized_text() {
        let err = RecoverableError::CommandExecution {
            text: "огонь".into(),
            detail: "keyboard busy".into(),
        };
        assert_eq!(
            err.user_message(),
            "Command execution failed for \"огонь\": keyboard busy"
        );
    }
}
