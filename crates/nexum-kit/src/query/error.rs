//! Query error types.

use std::fmt;

/// Error type for query operations.
#[derive(Clone, Debug)]
pub enum QueryError {
    /// Not connected to any account.
    NotConnected,

    /// Invalid query key for the operation.
    InvalidKey,

    /// RPC error occurred.
    Rpc(String),

    /// Resource not found (e.g., no ENS name for address).
    NotFound(String),

    /// Query was cancelled.
    Cancelled,

    /// Query timed out.
    Timeout,

    /// Custom error.
    Custom(String),
}

impl fmt::Display for QueryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            QueryError::NotConnected => write!(f, "Not connected to any account"),
            QueryError::InvalidKey => write!(f, "Invalid query key"),
            QueryError::Rpc(msg) => write!(f, "RPC error: {}", msg),
            QueryError::NotFound(msg) => write!(f, "Not found: {}", msg),
            QueryError::Cancelled => write!(f, "Query cancelled"),
            QueryError::Timeout => write!(f, "Query timed out"),
            QueryError::Custom(msg) => write!(f, "{}", msg),
        }
    }
}

impl std::error::Error for QueryError {}

impl QueryError {
    /// Create an RPC error from any error type.
    pub fn rpc<E: fmt::Display>(e: E) -> Self {
        QueryError::Rpc(e.to_string())
    }

    /// Create a custom error.
    pub fn custom<S: Into<String>>(msg: S) -> Self {
        QueryError::Custom(msg.into())
    }
}
