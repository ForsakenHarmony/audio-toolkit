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
        if matches!(
            error.downcast_ref::<redb::DatabaseError>(),
            Some(redb::DatabaseError::DatabaseAlreadyOpen)
        ) {
            return Self::Busy;
        }
        // Each redb operation returns its own error type through anyhow.
        let message = format!("{error:#}");
        if error.is::<redb::DatabaseError>()
            || error.is::<redb::TransactionError>()
            || error.is::<redb::TableError>()
            || error.is::<redb::StorageError>()
            || error.is::<redb::SetDurabilityError>()
            || error.is::<redb::CommitError>()
            || error.is::<redb::BackendError>()
        {
            Self::Database(message)
        } else {
            Self::Other(message)
        }
    }
}
