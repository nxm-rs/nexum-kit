//! Authentication types for Sign-In with Ethereum (SIWE).
//!
//! This module provides framework-agnostic authentication primitives using
//! [EIP-4361](https://eips.ethereum.org/EIPS/eip-4361) (Sign-In with Ethereum).
//!
//! The [`AuthenticationAdapter`] trait defines the interface for authentication
//! backends, while [`AuthenticationStatus`] tracks the current auth state.

use alloy::primitives::{Address, Bytes};

/// Re-export alloy-siwe types for convenience.
pub use alloy_siwe::{Message as SiweMessage, MessageBuilder, TimeStamp, VerificationOpts, Version};

/// Authentication status for SIWE sessions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum AuthenticationStatus {
    /// Initial check in progress (e.g., validating existing session).
    #[default]
    Loading,
    /// User is not authenticated.
    Unauthenticated,
    /// User is authenticated with a valid session.
    Authenticated,
}

impl AuthenticationStatus {
    /// Returns `true` if the status is [`AuthenticationStatus::Loading`].
    pub fn is_loading(&self) -> bool {
        matches!(self, Self::Loading)
    }

    /// Returns `true` if the status is [`AuthenticationStatus::Unauthenticated`].
    pub fn is_unauthenticated(&self) -> bool {
        matches!(self, Self::Unauthenticated)
    }

    /// Returns `true` if the status is [`AuthenticationStatus::Authenticated`].
    pub fn is_authenticated(&self) -> bool {
        matches!(self, Self::Authenticated)
    }
}

/// Arguments for creating a SIWE authentication message.
#[derive(Debug, Clone)]
pub struct CreateMessageArgs {
    /// The nonce from the authentication backend.
    pub nonce: String,
    /// The Ethereum address performing the authentication.
    pub address: Address,
    /// The chain ID of the connected network.
    pub chain_id: u64,
}

/// Error type for authentication operations.
#[derive(Debug, Clone, thiserror::Error)]
pub enum AuthError {
    /// Failed to fetch nonce from backend.
    #[error("Failed to fetch nonce: {0}")]
    NonceFetch(String),

    /// Failed to verify signature.
    #[error("Verification failed: {0}")]
    Verification(String),

    /// Failed to sign out.
    #[error("Sign out failed: {0}")]
    SignOut(String),

    /// User rejected the signature request.
    #[error("User rejected signature request")]
    UserRejected,

    /// Network error.
    #[error("Network error: {0}")]
    Network(String),

    /// Session expired.
    #[error("Session expired")]
    SessionExpired,

    /// Invalid message format.
    #[error("Invalid message: {0}")]
    InvalidMessage(String),

    /// Other error.
    #[error("{0}")]
    Other(String),
}

/// Framework-agnostic authentication adapter trait.
///
/// Implement this trait to integrate SIWE authentication with your backend.
/// The adapter handles nonce fetching, message creation, verification, and sign-out.
///
/// # Example
///
/// ```ignore
/// use lattice_core::auth::{AuthenticationAdapter, CreateMessageArgs, AuthError, SiweMessage};
///
/// struct MyAuthAdapter {
///     api_base: String,
/// }
///
/// #[async_trait::async_trait(?Send)]
/// impl AuthenticationAdapter for MyAuthAdapter {
///     async fn get_nonce(&self) -> Result<String, AuthError> {
///         // Fetch nonce from your backend
///     }
///
///     fn create_message(&self, args: CreateMessageArgs) -> SiweMessage {
///         SiweMessage::builder()
///             .domain("example.com".parse().unwrap())
///             .address(args.address)
///             .uri("https://example.com".parse().unwrap())
///             .chain_id(args.chain_id)
///             .nonce(args.nonce)
///             .issued_at(time::OffsetDateTime::now_utc().into())
///             .build()
///     }
///
///     async fn verify(&self, message: SiweMessage, signature: Bytes) -> Result<bool, AuthError> {
///         // Send to backend for verification
///     }
///
///     async fn sign_out(&self) -> Result<(), AuthError> {
///         // Call backend to invalidate session
///     }
/// }
/// ```
#[async_trait::async_trait(?Send)]
pub trait AuthenticationAdapter: Send + Sync {
    /// Fetch a fresh nonce from the authentication backend.
    ///
    /// The nonce should be stored server-side and associated with the session
    /// to prevent replay attacks.
    async fn get_nonce(&self) -> Result<String, AuthError>;

    /// Create a SIWE message for the user to sign.
    ///
    /// Uses [`alloy_siwe::MessageBuilder`] to construct the message with
    /// the provided nonce, address, and chain ID.
    fn create_message(&self, args: CreateMessageArgs) -> SiweMessage;

    /// Verify the signed message with the authentication backend.
    ///
    /// The backend should:
    /// 1. Parse the message string
    /// 2. Verify the signature matches the message
    /// 3. Validate nonce, domain, and time constraints
    /// 4. Create a session on success
    ///
    /// Returns `true` if verification succeeded and a session was created.
    async fn verify(&self, message: SiweMessage, signature: Bytes) -> Result<bool, AuthError>;

    /// Sign out and invalidate the current session.
    async fn sign_out(&self) -> Result<(), AuthError>;

    /// Check if there's an existing authenticated session.
    ///
    /// Returns the authenticated address if there's an active session.
    /// This should be called on app startup to restore auth state.
    async fn get_session(&self) -> Result<Option<String>, AuthError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_authentication_status_helpers() {
        assert!(AuthenticationStatus::Loading.is_loading());
        assert!(!AuthenticationStatus::Loading.is_authenticated());
        assert!(!AuthenticationStatus::Loading.is_unauthenticated());

        assert!(AuthenticationStatus::Authenticated.is_authenticated());
        assert!(!AuthenticationStatus::Authenticated.is_loading());

        assert!(AuthenticationStatus::Unauthenticated.is_unauthenticated());
        assert!(!AuthenticationStatus::Unauthenticated.is_authenticated());
    }

    #[test]
    fn test_default_status() {
        assert_eq!(AuthenticationStatus::default(), AuthenticationStatus::Loading);
    }
}
