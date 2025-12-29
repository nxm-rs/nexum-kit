//! EIP-1193 error types.

use alloy::transports::{TransportError, TransportErrorKind};
use alloy_json_rpc::ErrorPayload;
use thiserror::Error;
use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;

/// [EIP-1193] provider error.
///
/// Covers wallet-specific error codes (4000-4999) from the EIP-1193 specification.
///
/// [EIP-1193]: https://eips.ethereum.org/EIPS/eip-1193
#[derive(Debug, Error)]
pub enum Eip1193Error {
    /// User rejected the request (4001).
    #[error("User rejected the request")]
    UserRejectedRequest,

    /// Request not authorized (4100).
    #[error("Unauthorized: {0}")]
    Unauthorized(String),

    /// Method not supported (4200).
    #[error("Unsupported method: {0}")]
    UnsupportedMethod(String),

    /// Provider disconnected from all chains (4900).
    #[error("Provider disconnected")]
    Disconnected,

    /// Provider not connected to requested chain (4901).
    #[error("Not connected to chain {0}")]
    ChainDisconnected(u64),

    /// Chain not added to provider (4902).
    #[error("Chain {0} not added")]
    UnrecognizedChain(u64),

    /// JavaScript error.
    #[error("JS error: {0}")]
    JsError(String),

    /// Unknown error code.
    #[error("Error {code}: {message}")]
    UnknownError {
        /// Error code.
        code: i32,
        /// Error message.
        message: String,
    },

    /// Serialization error.
    #[error("Serialization: {0}")]
    SerializationError(String),

    /// No address has been set on the provider.
    #[error("No address set - call set_address() first")]
    NotConnected,

    /// No chain ID has been set on the provider.
    #[error("No chain ID set - call set_chain_id() first")]
    NoChainId,
}

impl Eip1193Error {
    /// Creates an error from an Alloy [`ErrorPayload`].
    pub fn from_error_payload<T>(payload: &ErrorPayload<T>) -> Self {
        Self::from_code(payload.code as i32, payload.message.to_string())
    }

    /// Parses an error from a [`JsValue`].
    pub fn from_js_value(value: JsValue) -> Self {
        if let Some(obj) = value.as_ref().dyn_ref::<web_sys::js_sys::Object>() {
            let code = web_sys::js_sys::Reflect::get(obj, &"code".into())
                .ok()
                .and_then(|v| v.as_f64())
                .map(|f| f as i32);

            let message = web_sys::js_sys::Reflect::get(obj, &"message".into())
                .ok()
                .and_then(|v| v.as_string())
                .unwrap_or_else(|| "Unknown error".into());

            if let Some(code) = code {
                return Self::from_code(code, message);
            }
        }

        Self::JsError(value.as_string().unwrap_or_else(|| format!("{:?}", value)))
    }

    /// Creates an error from a code and message.
    pub fn from_code(code: i32, message: String) -> Self {
        match code {
            4001 => Self::UserRejectedRequest,
            4100 => Self::Unauthorized(message),
            4200 => Self::UnsupportedMethod(message),
            4900 => Self::Disconnected,
            4901 => Self::ChainDisconnected(parse_chain_id(&message).unwrap_or(0)),
            4902 => Self::UnrecognizedChain(parse_chain_id(&message).unwrap_or(0)),
            _ => Self::UnknownError { code, message },
        }
    }

    /// Returns the EIP-1193 error code.
    pub fn code(&self) -> i32 {
        match self {
            Self::UserRejectedRequest => 4001,
            Self::Unauthorized(_) => 4100,
            Self::UnsupportedMethod(_) => 4200,
            Self::Disconnected => 4900,
            Self::ChainDisconnected(_) => 4901,
            Self::UnrecognizedChain(_) => 4902,
            Self::UnknownError { code, .. } => *code,
            Self::JsError(_) | Self::SerializationError(_) | Self::NotConnected | Self::NoChainId => 0,
        }
    }

    /// Returns true if the user rejected the request.
    pub fn is_user_rejection(&self) -> bool {
        matches!(self, Self::UserRejectedRequest)
    }

    /// Returns true if the error is authorization-related.
    pub fn is_authorization_error(&self) -> bool {
        matches!(self, Self::Unauthorized(_) | Self::UserRejectedRequest)
    }

    /// Returns true if the error is chain-related.
    pub fn is_chain_error(&self) -> bool {
        matches!(
            self,
            Self::Disconnected | Self::ChainDisconnected(_) | Self::UnrecognizedChain(_)
        )
    }

    /// Converts to an Alloy [`TransportError`].
    pub fn into_transport_error(self) -> TransportError {
        TransportErrorKind::custom(self)
    }

    /// Attempts to extract an [`Eip1193Error`] from a [`TransportError`].
    pub fn from_transport_error(err: &TransportError) -> Option<Self> {
        let s = err.to_string();
        if s.contains("User rejected") || s.contains("4001") {
            Some(Self::UserRejectedRequest)
        } else if s.contains("4100") || s.contains("Unauthorized") {
            Some(Self::Unauthorized(s))
        } else if s.contains("4200") || s.contains("Unsupported method") {
            Some(Self::UnsupportedMethod(s))
        } else if s.contains("4900") || s.contains("Disconnected") {
            Some(Self::Disconnected)
        } else if s.contains("4901") {
            Some(Self::ChainDisconnected(0))
        } else if s.contains("4902") {
            Some(Self::UnrecognizedChain(0))
        } else {
            None
        }
    }

    /// Returns a user-friendly error message.
    pub fn user_message(&self) -> String {
        match self {
            Self::UserRejectedRequest => "Cancelled by user".into(),
            Self::Unauthorized(_) => "Please connect your wallet first".into(),
            Self::UnsupportedMethod(_) => "Not supported by your wallet".into(),
            Self::Disconnected | Self::NotConnected => "Wallet not connected".into(),
            Self::NoChainId => "No network selected".into(),
            Self::ChainDisconnected(id) => format!("Switch to chain {}", id),
            Self::UnrecognizedChain(id) => format!("Add chain {} to wallet", id),
            _ => self.to_string(),
        }
    }
}

fn parse_chain_id(message: &str) -> Option<u64> {
    message
        .split_whitespace()
        .find(|s| s.starts_with("0x") || s.chars().all(|c| c.is_ascii_digit()))
        .and_then(|s| {
            if s.starts_with("0x") {
                u64::from_str_radix(s.trim_start_matches("0x"), 16).ok()
            } else {
                s.parse().ok()
            }
        })
}

impl From<Eip1193Error> for TransportError {
    fn from(err: Eip1193Error) -> Self {
        err.into_transport_error()
    }
}

impl From<JsValue> for Eip1193Error {
    fn from(value: JsValue) -> Self {
        Self::from_js_value(value)
    }
}

impl From<serde_json::Error> for Eip1193Error {
    fn from(err: serde_json::Error) -> Self {
        Self::SerializationError(err.to_string())
    }
}

impl From<Eip1193Error> for JsValue {
    fn from(err: Eip1193Error) -> Self {
        JsValue::from_str(&err.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_codes() {
        assert_eq!(Eip1193Error::UserRejectedRequest.code(), 4001);
        assert_eq!(Eip1193Error::Unauthorized("test".into()).code(), 4100);
        assert_eq!(Eip1193Error::ChainDisconnected(137).code(), 4901);
    }

    #[test]
    fn test_from_code() {
        assert!(matches!(
            Eip1193Error::from_code(4001, "".into()),
            Eip1193Error::UserRejectedRequest
        ));
        assert!(matches!(
            Eip1193Error::from_code(-32602, "Invalid".into()),
            Eip1193Error::UnknownError { .. }
        ));
    }

    #[test]
    fn test_classification() {
        assert!(Eip1193Error::UserRejectedRequest.is_user_rejection());
        assert!(Eip1193Error::ChainDisconnected(1).is_chain_error());
        assert!(Eip1193Error::Unauthorized("".into()).is_authorization_error());
    }
}
