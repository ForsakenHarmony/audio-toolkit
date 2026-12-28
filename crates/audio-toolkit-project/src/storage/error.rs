/// Failures that file commands need to handle separately.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum FileError {
    /// The file changed or its saved contents could not be verified.
    /// Offer Save As to a different path so both versions survive.
    #[error("project file changed externally")]
    ExternalChange,
    #[error("project file is busy")]
    Busy,
    #[error("unsupported project version {version} (supported versions {min} to {max})")]
    UnsupportedVersion { version: u64, min: u64, max: u64 },
    #[error("project database error: {0}")]
    Database(String),
    #[error("{0}")]
    Other(String),
}

impl From<anyhow::Error> for FileError {
    fn from(error: anyhow::Error) -> Self {
        if let Some(kind) = error.downcast_ref::<Self>() {
            return kind.clone();
        }
        match error.downcast_ref::<redb::DatabaseError>() {
            Some(redb::DatabaseError::DatabaseAlreadyOpen) => Self::Busy,
            Some(reason) => Self::Database(reason.to_string()),
            None => Self::Other(format!("{error:#}")),
        }
    }
}
