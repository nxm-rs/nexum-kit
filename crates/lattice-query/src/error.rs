//! Query error types.

use thiserror::Error;

/// Error type for query operations.
#[derive(Clone, Debug, Error)]
pub enum QueryError {
    /// Not connected to any account.
    #[error("Not connected to any account")]
    NotConnected,

    /// Invalid query key for the operation.
    #[error("Invalid query key")]
    InvalidKey,

    /// RPC error occurred.
    #[error("RPC error: {0}")]
    Rpc(String),

    /// ABI decoding error.
    #[error("Decode error: {0}")]
    Decode(String),

    /// Resource not found (e.g., no ENS name for address).
    #[error("Not found: {0}")]
    NotFound(String),

    /// Query was cancelled.
    #[error("Query cancelled")]
    Cancelled,

    /// Query timed out.
    #[error("Query timed out")]
    Timeout,

    /// Custom error.
    #[error("{0}")]
    Custom(String),
}

impl QueryError {
    /// Create an RPC error from any error type.
    pub fn rpc<E: std::fmt::Display>(e: E) -> Self {
        QueryError::Rpc(e.to_string())
    }

    /// Create a custom error.
    pub fn custom<S: Into<String>>(msg: S) -> Self {
        QueryError::Custom(msg.into())
    }
}
