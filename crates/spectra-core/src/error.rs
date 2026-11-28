use thiserror::Error;

/// Everything that can go wrong in the core. Variants describe what the caller
/// did or what state was found, so the UI can map them to messages.
#[derive(Debug, Error)]
pub enum Error {
    /// Input was rejected before touching the database.
    #[error("{0}")]
    Invalid(String),
    /// The referenced entity does not exist.
    #[error("{0} not found")]
    NotFound(&'static str),
    /// The change would violate a uniqueness rule.
    #[error("{0}")]
    Conflict(String),
    /// The export is from another Broker than the Account's (ADR 0007).
    /// Both are display names.
    #[error(
        "This export is from {file_broker}, but the Account belongs to {account_broker}. \
         Import it into a {file_broker} Account instead."
    )]
    BrokerMismatch {
        account_broker: String,
        file_broker: String,
    },
    #[error("database error: {0}")]
    Database(#[from] rusqlite::Error),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;
