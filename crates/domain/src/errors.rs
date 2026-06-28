use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("audio error: {msg}")]
    Audio { msg: String },

    #[error("VAD error: {msg}")]
    Vad { msg: String },

    #[error("STT error: {msg}")]
    Stt { msg: String },

    #[error("keyboard error: {msg}")]
    Keyboard { msg: String },

    #[error("config error: {msg}")]
    Config { msg: String },

    #[error("profile error: {msg}")]
    Profile { msg: String },

    #[error("invalid argument: {message}")]
    InvalidArgument { message: String },

    #[error("{entity} not found: {id}")]
    NotFound { entity: String, id: String },

    #[error("I/O error: {msg}")]
    Io { msg: String },

    #[error("{message}")]
    Other { message: String },
}

pub type AppResult<T> = Result<T, AppError>;

#[cfg(test)]
mod tests {
    use super::AppError;

    fn display(e: &AppError) -> String {
        e.to_string()
    }

    #[test]
    fn display_audio() {
        let e = AppError::Audio {
            msg: "device lost".into(),
        };
        assert_eq!(display(&e), "audio error: device lost");
    }

    #[test]
    fn display_vad() {
        let e = AppError::Vad {
            msg: "model failed".into(),
        };
        assert_eq!(display(&e), "VAD error: model failed");
    }

    #[test]
    fn display_stt() {
        let e = AppError::Stt {
            msg: "timeout".into(),
        };
        assert_eq!(display(&e), "STT error: timeout");
    }

    #[test]
    fn display_keyboard() {
        let e = AppError::Keyboard {
            msg: "send failed".into(),
        };
        assert_eq!(display(&e), "keyboard error: send failed");
    }

    #[test]
    fn display_config() {
        let e = AppError::Config {
            msg: "bad yaml".into(),
        };
        assert_eq!(display(&e), "config error: bad yaml");
    }

    #[test]
    fn display_profile() {
        let e = AppError::Profile {
            msg: "missing key".into(),
        };
        assert_eq!(display(&e), "profile error: missing key");
    }

    #[test]
    fn display_invalid_argument() {
        let e = AppError::InvalidArgument {
            message: "negative volume".into(),
        };
        assert_eq!(display(&e), "invalid argument: negative volume");
    }

    #[test]
    fn display_not_found() {
        let e = AppError::NotFound {
            entity: "Profile".into(),
            id: "default".into(),
        };
        assert_eq!(display(&e), "Profile not found: default");
    }

    #[test]
    fn display_io() {
        let e = AppError::Io {
            msg: "permission denied".into(),
        };
        assert_eq!(display(&e), "I/O error: permission denied");
    }

    #[test]
    fn display_other() {
        let e = AppError::Other {
            message: "something went wrong".into(),
        };
        assert_eq!(display(&e), "something went wrong");
    }
}
