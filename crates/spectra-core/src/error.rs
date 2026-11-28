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
    /// `account` is the Account's name; the Brokers are display names. The
    /// message is the one the UI shows.
    #[error(
        "This is a {file_broker} export, but {account} is a {account_broker} Account. \
         Import it into a {file_broker} Account, or choose an export from {account_broker}."
    )]
    BrokerMismatch {
        account: String,
        account_broker: String,
        file_broker: String,
    },
    #[error("database error: {0}")]
    Database(#[from] rusqlite::Error),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;
