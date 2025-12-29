//! Account connector traits and types.
//!
//! This module provides the wallet connection infrastructure:
//! - Core traits for connectors (metadata, lifecycle, events)
//! - EIP-1193 injected provider support
//! - EIP-6963 wallet discovery
//! - Concrete connectors (MetaMask, etc.)
//! - EIP-3326/3085 chain switching

mod eip1193;
mod eip6963;
pub mod eips;
mod injected;
mod metamask;
mod state;

use alloy::network::Ethereum;
use alloy::primitives::Address;
use alloy::providers::{Provider, RootProvider};
use alloy_chains::Chain;
use alloy_eip1193::{Eip1193, Eip1193Signer};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::fmt::Debug;

use crate::LatticeError;

// Re-export submodules
pub use eip1193::{
    Eip1193Connector, Eip1193Events, EventHandle, InjectedProvider, ListenerStorage,
    ProviderConnectInfo, ProviderMessage, ProviderRpcError,
};
pub use eip6963::{setup_eip6963_discovery, Eip6963Connector, EIP6963Provider, EIP6963ProviderInfo};
pub use eips::{Eip3085AddChain, Eip3326SwitchChain, SwitchOrAddChain};
pub use injected::{get_injected_provider, has_provider_flag, is_metamask, ProviderFlag};
pub use metamask::MetaMaskConnector;
pub use state::{ConnectorState, RpcUrlResolver, StateChangeCallback};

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

/// Method used by a connector to establish a connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectorMethod {
    Injected,
    WalletConnect,
    MobileDeepLink,
    Hardware,
}

/// Trait for types that can produce Alloy-compatible provider types.
pub trait IntoAlloyProvider: Debug + Send + Sync {
    /// Create a [`RootProvider<Ethereum>`] for blockchain operations.
    fn provider(&self) -> RootProvider<Ethereum>;

    /// Returns the [`Eip1193`] provider for use with `ProviderBuilder`.
    ///
    /// The returned provider maintains shared state for address and chain ID.
    /// Use `set_address` and `set_chain_id` to update state from event handlers.
    fn eip1193(&self) -> Eip1193;

    /// Create a signer for message signing.
    ///
    /// The signer shares state with the provider returned by `eip1193()`.
    /// Address and chain ID are read dynamically from shared state.
    ///
    /// Returns `None` for connectors that don't support direct signing
    /// (e.g., WalletConnect which handles signing differently).
    fn signer(&self) -> Option<Eip1193Signer> {
        None
    }
}

/// Connector metadata and availability.
pub trait ConnectorMetadata: IntoAlloyProvider {
    fn metadata(&self) -> &ConnectorInfo;
    fn is_installed(&self) -> bool;

    fn preferred_method(&self) -> ConnectorMethod {
        if self.is_installed() {
            ConnectorMethod::Injected
        } else {
            ConnectorMethod::WalletConnect
        }
    }

    fn mobile_uri(&self, _wc_uri: &str) -> Option<String> {
        None
    }

    fn qr_code_uri(&self, wc_uri: &str) -> Option<String> {
        Some(wc_uri.to_string())
    }
}

/// Connector lifecycle management.
#[async_trait(?Send)]
pub trait ConnectorLifecycle: IntoAlloyProvider {
    /// Request connection, returns primary address.
    async fn connect(&self) -> Result<Address, LatticeError>;

    /// Silent reconnection (no UI prompts).
    async fn reconnect(&self) -> Result<Address, LatticeError> {
        self.connect().await
    }

    async fn disconnect(&self) -> Result<(), LatticeError>;

    async fn accounts(&self) -> Result<Vec<Address>, LatticeError> {
        self.provider()
            .get_accounts()
            .await
            .map_err(|e| LatticeError::provider(format!("Failed to get accounts: {:?}", e)))
    }

    async fn chain(&self) -> Result<Chain, LatticeError> {
        let chain_id = self.provider()
            .get_chain_id()
            .await
            .map_err(|e| LatticeError::provider(format!("Failed to get chain: {:?}", e)))?;
        Ok(Chain::from(chain_id))
    }
}

/// Event subscription for connector state changes.
pub trait ConnectorEvents: Send + Sync {
    fn on_accounts_changed(&self, callback: Box<dyn Fn(Vec<Address>) + 'static>);
    fn on_chain_changed(&self, callback: Box<dyn Fn(Chain) + 'static>);
    fn on_disconnect(&self, callback: Box<dyn Fn(DisconnectInfo) + 'static>);
    fn on_connect(&self, callback: Box<dyn Fn(ConnectInfo) + 'static>);
    fn remove_all_listeners(&self);
}

/// Complete connector: metadata + lifecycle + events + provider.
pub trait Connector: ConnectorMetadata + ConnectorLifecycle + ConnectorEvents {}

impl<T: ConnectorMetadata + ConnectorLifecycle + ConnectorEvents> Connector for T {}
