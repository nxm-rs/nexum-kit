//! Account connector traits
//!
//! Provides the core `AccountConnector` trait for connecting to Ethereum accounts
//! from various sources (browser extensions, hardware wallets, WalletConnect, etc.)
//!
//! EIP-specific functionality (like EIP-1193 events and chain switching) is
//! provided via extension traits in the `eips` submodule.

use alloy::primitives::Address;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::fmt::Debug;
use wasm_bindgen::JsValue;

use crate::config::AccountError;

// ============================================================================
// Metadata Types
// ============================================================================

/// Download URLs for different platforms
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DownloadUrls {
    pub android: Option<String>,
    pub ios: Option<String>,
    pub mobile: Option<String>,
    pub chrome: Option<String>,
    pub firefox: Option<String>,
    pub edge: Option<String>,
    pub safari: Option<String>,
    pub browser_extension: Option<String>,
    pub desktop: Option<String>,
}

/// Connector metadata - describes an account source's identity and download links
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectorMetadata {
    /// Unique identifier (e.g., "metamask", "ledger", "trezor")
    pub id: String,
    /// Display name (e.g., "MetaMask", "Ledger", "Trezor")
    pub name: String,
    /// EIP-6963 Reverse DNS namespace (e.g., "io.metamask")
    pub rdns: Option<String>,
    /// Icon URL or data URL
    pub icon_url: String,
    /// Icon background color (hex)
    pub icon_background: String,
    /// Accent color (hex)
    pub icon_accent: Option<String>,
    /// Download URLs for various platforms
    pub download_urls: Option<DownloadUrls>,
}

/// Connection method for an account source
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionMethod {
    /// Direct injection (browser extension)
    Injected,
    /// WalletConnect via QR code
    WalletConnect,
    /// Mobile deep linking
    MobileDeepLink,
    /// Hardware wallet (USB/Bluetooth)
    Hardware,
}

// ============================================================================
// Core AccountConnector Trait (dyn-compatible)
// ============================================================================

/// Core trait for account connectors
///
/// This trait is dyn-compatible, allowing connectors to be stored as
/// `Arc<dyn AccountConnector>`. Uses `async_trait` for async method support.
///
/// Account sources include:
/// - **Hardware**: Trezor, Ledger, Keycard (via USB/Bluetooth bridges)
/// - **Software**: Browser extensions (MetaMask, Rainbow), keystores
/// - **Mobile**: WalletConnect, mobile deep links
///
/// Note: We use `?Send` for async methods since WASM is single-threaded,
/// but require `Send + Sync` on the trait itself for storage in Leptos signals.
#[async_trait(?Send)]
pub trait AccountConnector: Debug + Send + Sync {
    /// Get connector metadata (id, name, icon, etc.)
    fn metadata(&self) -> &ConnectorMetadata;

    /// Check if the account source is available (e.g., extension installed)
    fn is_installed(&self) -> bool;

    /// Get the raw EIP-1193 provider object (window.ethereum or equivalent)
    ///
    /// Returns `None` for non-injected connectors (hardware wallets, etc.)
    fn provider(&self) -> Option<JsValue>;

    /// Request connection to the account source
    ///
    /// Returns the primary account address on success.
    async fn connect(&self) -> Result<Address, AccountError>;

    /// Attempt silent reconnection (for auto-reconnect on page load)
    ///
    /// Unlike `connect()`, this should not show any UI prompts.
    /// Returns an error if reconnection isn't possible.
    async fn reconnect(&self) -> Result<Address, AccountError> {
        // Default: just try to connect
        // Implementations can override for silent reconnection
        self.connect().await
    }

    /// Disconnect from the account source
    async fn disconnect(&self) -> Result<(), AccountError>;

    /// Get all connected account addresses
    async fn accounts(&self) -> Result<Vec<Address>, AccountError>;

    /// Get the current chain ID from the account source
    async fn chain_id(&self) -> Result<u64, AccountError>;

    /// Get the preferred connection method
    fn preferred_method(&self) -> ConnectionMethod {
        if self.is_installed() {
            ConnectionMethod::Injected
        } else {
            ConnectionMethod::WalletConnect
        }
    }

    /// Get mobile deep link URI if supported
    fn mobile_uri(&self, _wc_uri: &str) -> Option<String> {
        None
    }

    /// Get QR code URI for WalletConnect if supported
    fn qr_code_uri(&self, wc_uri: &str) -> Option<String> {
        Some(wc_uri.to_string())
    }
}
