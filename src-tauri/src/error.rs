use thiserror::Error;

#[derive(Error, Debug)]
pub enum GamePilotError {
    #[error("Database error: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Windows API error: {0}")]
    Windows(#[from] windows::core::Error),

    #[error("System info error: {0}")]
    SysInfo(String),

    #[error("Serialization error: {0}")]
    Serde(#[from] serde_json::Error),

    #[error("UUID error: {0}")]
    Uuid(#[from] uuid::Error),

    #[error("Not implemented: {0}")]
    NotImplemented(String),

    #[error("Invalid argument: {0}")]
    InvalidArgument(String),

    #[error("Not found: {0}")]
    NotFound(String),

    #[error("Permission denied: {0}")]
    PermissionDenied(String),

    #[error("Operation failed: {0}")]
    OperationFailed(String),
}

impl serde::Serialize for GamePilotError {
    fn serialize<S>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

impl From<GamePilotError> for String {
    fn from(err: GamePilotError) -> Self {
        err.to_string()
    }
}

pub type Result<T> = std::result::Result<T, GamePilotError>;
