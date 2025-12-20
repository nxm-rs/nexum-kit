//! Account connector traits and types.

use alloy::primitives::Address;
use alloy::providers::Provider;
use alloy_chains::Chain;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use super::IntoAlloyProvider;
use crate::config::AccountError;

/// Disconnect event info.
#[derive(Debug, Clone, Default)]
pub struct DisconnectInfo {
    pub code: Option<i32>,
    pub message: Option<String>,
}

/// Connect event info.
#[derive(Debug, Clone, Copy)]
pub struct ConnectInfo {
    pub chain: Chain,
}

/// Download URLs for different platforms.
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

/// Connector identity and metadata.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectorInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub rdns: Option<&'static str>,
    pub icon_url: &'static str,
    pub icon_background: &'static str,
    pub icon_accent: Option<&'static str>,
    pub download_urls: Option<DownloadUrls>,
}

/// Connection method for an account source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionMethod {
    Injected,
    WalletConnect,
    MobileDeepLink,
    Hardware,
}

/// Connector metadata and availability.
pub trait ConnectorMetadata: IntoAlloyProvider {
    fn metadata(&self) -> &ConnectorInfo;
    fn is_installed(&self) -> bool;

    fn preferred_method(&self) -> ConnectionMethod {
        if self.is_installed() {
            ConnectionMethod::Injected
        } else {
            ConnectionMethod::WalletConnect
        }
    }

    fn mobile_uri(&self, _wc_uri: &str) -> Option<String> {
        None
    }

    fn qr_code_uri(&self, wc_uri: &str) -> Option<String> {
        Some(wc_uri.to_string())
    }
}

/// Connection lifecycle management.
#[async_trait(?Send)]
pub trait ConnectionLifecycle: IntoAlloyProvider {
    /// Request connection, returns primary address.
    async fn connect(&self) -> Result<Address, AccountError>;

    /// Silent reconnection (no UI prompts).
    async fn reconnect(&self) -> Result<Address, AccountError> {
        self.connect().await
    }

    async fn disconnect(&self) -> Result<(), AccountError>;

    async fn accounts(&self) -> Result<Vec<Address>, AccountError> {
        self.provider()
            .get_accounts()
            .await
            .map_err(|e| AccountError::provider(format!("Failed to get accounts: {:?}", e)))
    }

    async fn chain(&self) -> Result<Chain, AccountError> {
        let chain_id = self.provider()
            .get_chain_id()
            .await
            .map_err(|e| AccountError::provider(format!("Failed to get chain: {:?}", e)))?;
        Ok(Chain::from(chain_id))
    }
}

/// Event subscription for connector state changes.
///
/// Connectors implement this to notify the application of state changes.
/// This is the generic interface used by `AccountState` - specific connector
/// types (like EIP-1193) may have richer event APIs that map to this.
///
/// Uses boxed callbacks for dyn-compatibility.
pub trait ConnectorEvents: Send + Sync {
    /// Subscribe to account changes. Called when wallet switches accounts.
    fn on_accounts_changed(&self, callback: Box<dyn Fn(Vec<Address>) + 'static>);

    /// Subscribe to chain changes. Called when wallet switches networks.
    fn on_chain_changed(&self, callback: Box<dyn Fn(Chain) + 'static>);

    /// Subscribe to disconnect events.
    fn on_disconnect(&self, callback: Box<dyn Fn(DisconnectInfo) + 'static>);

    /// Subscribe to connect events (e.g., reconnection).
    fn on_connect(&self, callback: Box<dyn Fn(ConnectInfo) + 'static>);

    /// Remove all event listeners.
    fn remove_all_listeners(&self);
}

/// Complete connector: metadata + lifecycle + events + provider.
pub trait AccountConnector: ConnectorMetadata + ConnectionLifecycle + ConnectorEvents {}

impl<T: ConnectorMetadata + ConnectionLifecycle + ConnectorEvents> AccountConnector for T {}
