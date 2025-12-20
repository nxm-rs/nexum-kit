//! Account connector traits
//!
//! Provides traits for connecting to Ethereum accounts from various sources
//! (browser extensions, hardware wallets, WalletConnect, etc.)
//!
//! The traits are split into composable pieces:
//! - [`ConnectorMetadata`]: Static metadata about a connector (name, icon, availability)
//! - [`ConnectionLifecycle`]: Connection management (connect, disconnect, etc.)
//! - [`AccountConnector`]: Combines all traits for a complete connector

use alloy::primitives::Address;
use alloy::providers::Provider;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use super::IntoAlloyProvider;
use crate::config::AccountError;

// ============================================================================
// Metadata Types
// ============================================================================

/// Download URLs for different platforms
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DownloadUrls {
    pub android: Option<&'static str>,
    pub ios: Option<&'static str>,
    pub mobile: Option<&'static str>,
    pub chrome: Option<&'static str>,
    pub firefox: Option<&'static str>,
    pub edge: Option<&'static str>,
    pub safari: Option<&'static str>,
    pub browser_extension: Option<&'static str>,
    pub desktop: Option<&'static str>,
}

/// Connector identity data - describes an account source's identity and download links
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectorId {
    /// Unique identifier (e.g., "metamask", "ledger", "trezor")
    pub id: &'static str,
    /// Display name (e.g., "MetaMask", "Ledger", "Trezor")
    pub name: &'static str,
    /// EIP-6963 Reverse DNS namespace (e.g., "io.metamask")
    pub rdns: Option<&'static str>,
    /// Icon URL or data URL
    pub icon_url: &'static str,
    /// Icon background color (hex)
    pub icon_background: &'static str,
    /// Accent color (hex)
    pub icon_accent: Option<&'static str>,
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
// ConnectorMetadata Trait
// ============================================================================

/// Metadata and availability information for a connector.
pub trait ConnectorMetadata: IntoAlloyProvider {
    /// Get connector metadata (id, name, icon, etc.)
    fn metadata(&self) -> &ConnectorId;

    /// Check if the account source is available (e.g., extension installed)
    fn is_installed(&self) -> bool;

    /// Get the preferred connection method.
    fn preferred_method(&self) -> ConnectionMethod {
        if self.is_installed() {
            ConnectionMethod::Injected
        } else {
            ConnectionMethod::WalletConnect
        }
    }

    /// Get mobile deep link URI if supported.
    fn mobile_uri(&self, _wc_uri: &str) -> Option<String> {
        None
    }

    /// Get QR code URI for WalletConnect if supported.
    fn qr_code_uri(&self, wc_uri: &str) -> Option<String> {
        Some(wc_uri.to_string())
    }
}

// ============================================================================
// ConnectionLifecycle Trait
// ============================================================================

/// Connection lifecycle management.
///
/// This trait handles the connection state transitions for an account source.
#[async_trait(?Send)]
pub trait ConnectionLifecycle: IntoAlloyProvider {
    /// Request connection to the account source.
    ///
    /// Returns the primary account address on success.
    async fn connect(&self) -> Result<Address, AccountError>;

    /// Attempt silent reconnection (for auto-reconnect on page load).
    ///
    /// Unlike `connect()`, this should not show any UI prompts.
    /// Returns an error if reconnection isn't possible.
    async fn reconnect(&self) -> Result<Address, AccountError> {
        self.connect().await
    }

    /// Disconnect from the account source.
    async fn disconnect(&self) -> Result<(), AccountError>;

    /// Get all connected account addresses.
    async fn accounts(&self) -> Result<Vec<Address>, AccountError> {
        self.provider()
            .get_accounts()
            .await
            .map_err(|e| AccountError::provider(format!("Failed to get accounts: {:?}", e)))
    }

    /// Get the current chain ID from the account source.
    async fn chain_id(&self) -> Result<u64, AccountError> {
        self.provider()
            .get_chain_id()
            .await
            .map_err(|e| AccountError::provider(format!("Failed to get chain ID: {:?}", e)))
    }
}

// ============================================================================
// AccountConnector Trait
// ============================================================================

/// Complete account connector combining metadata and lifecycle management.
///
/// This is the main trait that consumers will use. It composes:
/// - [`ConnectorMetadata`]: Identity, availability, and connection methods
/// - [`ConnectionLifecycle`]: Connection state management
/// - [`IntoAlloyProvider`]: Alloy provider integration
#[async_trait(?Send)]
pub trait AccountConnector: ConnectorMetadata + ConnectionLifecycle {}

// Blanket implementation for any type implementing both traits
impl<T: ConnectorMetadata + ConnectionLifecycle> AccountConnector for T {}
