//! Error types for account operations
//!
//! Provides typed errors with user-friendly messages for UI display.

use thiserror::Error;
use wasm_bindgen::JsCast;

/// Errors that can occur during account operations
#[derive(Debug, Clone, Error)]
pub enum AccountError {
    /// User rejected the connection request
    #[error("User rejected the request")]
    UserRejected,

    /// Account source (wallet extension, hardware wallet) not installed
    #[error("Account source not installed: {connector_name}")]
    NotInstalled {
        /// Name of the connector that's not installed
        connector_name: String,
    },

    /// Chain is not supported by the account source
    #[error("Chain not supported: {chain_id}")]
    ChainNotSupported {
        /// The unsupported chain ID
        chain_id: u64,
    },

    /// A request is already pending (e.g., connect dialog already open)
    #[error("Already processing a request")]
    PendingRequest,

    /// Connection attempt timed out
    #[error("Connection timeout")]
    Timeout,

    /// Not connected to any account
    #[error("Not connected to any account")]
    NotConnected,

    /// No RPC URL configured for the requested chain
    #[error("No RPC URL configured for chain {chain_id}")]
    NoRpcConfigured {
        /// The chain ID missing RPC configuration
        chain_id: u64,
    },

    /// Provider/RPC error
    #[error("Provider error{}: {message}", code.map(|c| format!(" ({})", c)).unwrap_or_default())]
    ProviderError {
        /// Error message
        message: String,
        /// Optional error code (EIP-1193 error codes)
        code: Option<i32>,
    },

    /// Unknown or unexpected error
    #[error("Unknown error: {0}")]
    Unknown(String),
}

impl AccountError {
    /// Create a provider error from a message
    pub fn provider(message: impl Into<String>) -> Self {
        Self::ProviderError {
            message: message.into(),
            code: None,
        }
    }

    /// Create a provider error with code
    pub fn provider_with_code(message: impl Into<String>, code: i32) -> Self {
        Self::ProviderError {
            message: message.into(),
            code: Some(code),
        }
    }

    /// Get a user-friendly message for UI display
    pub fn user_message(&self) -> String {
        match self {
            Self::UserRejected => "Connection cancelled".to_string(),
            Self::NotInstalled { connector_name } => {
                format!("{} is not installed", connector_name)
            }
            Self::ChainNotSupported { chain_id } => {
                format!("Chain {} is not supported", chain_id)
            }
            Self::PendingRequest => "A request is already pending".to_string(),
            Self::Timeout => "Connection timed out".to_string(),
            Self::NotConnected => "No account connected".to_string(),
            Self::NoRpcConfigured { chain_id } => {
                format!("No RPC URL configured for chain {}", chain_id)
            }
            Self::ProviderError { message, .. } => message.clone(),
            Self::Unknown(msg) => msg.clone(),
        }
    }

    /// Get the EIP-1193 error code if available
    pub fn code(&self) -> Option<i32> {
        match self {
            Self::UserRejected => Some(4001),
            Self::PendingRequest => Some(-32002),
            Self::ChainNotSupported { .. } => Some(4902),
            Self::ProviderError { code, .. } => *code,
            _ => None,
        }
    }
}

impl From<wasm_bindgen::JsValue> for AccountError {
    fn from(value: wasm_bindgen::JsValue) -> Self {
        // Try to extract error message from JsValue
        let message = if let Some(s) = value.as_string() {
            s
        } else if let Some(err) = value.dyn_ref::<js_sys::Error>() {
            err.message().into()
        } else {
            format!("{:?}", value)
        };

        // Check for known error patterns
        if message.contains("User rejected") || message.contains("user rejected") {
            Self::UserRejected
        } else if message.contains("already pending") || message.contains("-32002") {
            Self::PendingRequest
        } else if message.contains("Unrecognized chain") || message.contains("4902") {
            // Try to extract chain ID from message
            Self::ChainNotSupported { chain_id: 0 }
        } else {
            Self::Unknown(message)
        }
    }
}
