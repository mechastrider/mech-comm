use mech_comm_application::dto::Language;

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
    ModelDownload(String),
}

impl RecoverableError {
    pub fn user_message(&self, lang: Language) -> String {
        match lang {
            Language::En => self.user_message_en(),
            Language::Ru => self.user_message_ru(),
        }
    }

    fn user_message_en(&self) -> String {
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
            Self::ModelDownload(detail) => format!("Model download failed: {detail}"),
        }
    }

    fn user_message_ru(&self) -> String {
        match self {
            Self::ProfileLoad { name, detail } => {
                format!("Не удалось загрузить профиль «{name}»: {detail}")
            }
            Self::ProfilePersist(detail) => {
                format!("Не удалось сохранить выбор профиля: {detail}")
            }
            Self::DeviceChange(detail) => {
                format!("Не удалось сменить аудиоустройство: {detail}")
            }
            Self::DevicePersist(detail) => {
                format!("Не удалось сохранить выбор устройства: {detail}")
            }
            Self::ApplySettings(detail) => format!("Не удалось применить настройки: {detail}"),
            Self::ApplyBusy => {
                "Настройки уже применяются; дождитесь завершения текущей операции".into()
            }
            Self::StartPipeline(detail) => format!("Не удалось запустить пайплайн: {detail}"),
            Self::CommandExecution { text, detail } => {
                format!("Не удалось выполнить команду «{text}»: {detail}")
            }
            Self::PersistSettings(detail) => format!("Не удалось сохранить настройки: {detail}"),
            Self::EventFilterPersist(detail) => {
                format!("Не удалось сохранить фильтр журнала: {detail}")
            }
            Self::SidePanelPersist(detail) => {
                format!("Не удалось сохранить состояние панели: {detail}")
            }
            Self::ProblemReport(detail) => {
                format!("Не удалось сохранить STT-отчёт о проблеме: {detail}")
            }
            Self::ModelDownload(detail) => format!("Не удалось скачать модель: {detail}"),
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
            err.user_message(Language::En),
            "Failed to load profile \"mw5\": file not found"
        );
        assert_eq!(
            err.user_message(Language::Ru),
            "Не удалось загрузить профиль «mw5»: file not found"
        );
    }

    #[test]
    fn command_execution_message_includes_recognized_text() {
        let err = RecoverableError::CommandExecution {
            text: "огонь".into(),
            detail: "keyboard busy".into(),
        };
        assert_eq!(
            err.user_message(Language::En),
            "Command execution failed for \"огонь\": keyboard busy"
        );
    }

    #[test]
    fn every_variant_localizes_in_all_languages() {
        let variants = [
            RecoverableError::ProfileLoad {
                name: "p".into(),
                detail: "d".into(),
            },
            RecoverableError::ProfilePersist("d".into()),
            RecoverableError::DeviceChange("d".into()),
            RecoverableError::DevicePersist("d".into()),
            RecoverableError::ApplySettings("d".into()),
            RecoverableError::ApplyBusy,
            RecoverableError::StartPipeline("d".into()),
            RecoverableError::CommandExecution {
                text: "t".into(),
                detail: "d".into(),
            },
            RecoverableError::PersistSettings("d".into()),
            RecoverableError::EventFilterPersist("d".into()),
            RecoverableError::SidePanelPersist("d".into()),
            RecoverableError::ProblemReport("d".into()),
            RecoverableError::ModelDownload("d".into()),
        ];
        for err in &variants {
            for lang in Language::ALL {
                assert!(!err.user_message(lang).is_empty());
            }
        }
    }
}
