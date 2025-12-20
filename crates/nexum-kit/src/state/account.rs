//! Account state management
//!
//! Provides the central `AccountState` for managing account connection lifecycle.
//! Uses Leptos signals for reactive state management.

use std::sync::Arc;

use alloy::primitives::Address;
use alloy::providers::ProviderBuilder;
use leptos::prelude::*;

use crate::account::AccountConnector;
use crate::config::AccountError;

/// Connection status enum
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionStatus {
    /// Not connected to any account
    Disconnected,
    /// Connection in progress
    Connecting,
    /// Attempting to reconnect (silent, no UI prompts)
    Reconnecting,
    /// Successfully connected
    Connected,
}

/// Combined provider type: Arc<dyn Provider> for Leptos signal compatibility
pub type AccountProvider = Arc<dyn alloy::providers::Provider>;

/// Account state - manages account connection lifecycle
///
/// Central state for all account-related data. Uses Leptos signals for
/// fine-grained reactivity. This struct is Copy since all fields are signals.
///
/// Provides an Alloy provider that combines:
/// - HTTP transport for blockchain RPC (from config)
/// - EIP-1193 signer for wallet signing operations
#[derive(Clone, Copy)]
pub struct AccountState {
    /// Current connection status
    pub status: RwSignal<ConnectionStatus>,
    /// Connected account address
    pub address: RwSignal<Option<Address>>,
    /// Current chain ID
    pub chain_id: RwSignal<Option<u64>>,
    /// ID of the connected connector
    pub connector_id: RwSignal<Option<&'static str>>,
    /// Active connector instance
    pub connector: RwSignal<Option<Arc<dyn AccountConnector>>>,
    /// Alloy provider for blockchain operations
    pub provider: RwSignal<Option<AccountProvider>>,
    /// Last error that occurred
    pub error: RwSignal<Option<AccountError>>,
}

impl Default for AccountState {
    fn default() -> Self {
        Self::new()
    }
}

impl AccountState {
    /// Create new account state
    pub fn new() -> Self {
        Self {
            status: RwSignal::new(ConnectionStatus::Disconnected),
            address: RwSignal::new(None),
            chain_id: RwSignal::new(None),
            connector_id: RwSignal::new(None),
            connector: RwSignal::new(None),
            provider: RwSignal::new(None),
            error: RwSignal::new(None),
        }
    }

    /// Get the Alloy provider if connected
    pub fn get_provider(&self) -> Option<AccountProvider> {
        self.provider.get()
    }

    /// Check if currently connected
    pub fn is_connected(&self) -> bool {
        matches!(self.status.get(), ConnectionStatus::Connected)
    }

    /// Check if currently connecting
    pub fn is_connecting(&self) -> bool {
        matches!(self.status.get(), ConnectionStatus::Connecting)
    }

    /// Check if currently reconnecting
    pub fn is_reconnecting(&self) -> bool {
        matches!(self.status.get(), ConnectionStatus::Reconnecting)
    }

    /// Connect to an account via a connector
    ///
    /// The `rpc_url_fn` is used to look up RPC URLs for chain IDs.
    pub async fn connect<F>(&self, connector: Arc<dyn AccountConnector>, rpc_url_fn: F) -> Result<(), AccountError>
    where
        F: Fn(u64) -> Option<String>,
    {
        // Prevent duplicate connection attempts
        if self.status.get_untracked() == ConnectionStatus::Connecting {
            log::warn!("Connection already in progress, ignoring duplicate request");
            return Err(AccountError::PendingRequest);
        }

        // Already connected to this connector
        if self.status.get_untracked() == ConnectionStatus::Connected
            && self.connector_id.get_untracked() == Some(connector.metadata().id) {
            log::info!("Already connected to {}", connector.metadata().name);
            return Ok(());
        }

        log::info!("Connecting to: {}", connector.metadata().name);
        self.status.set(ConnectionStatus::Connecting);
        self.error.set(None);

        match connector.connect().await {
            Ok(address) => {
                self.finalize_connection(connector, address, &rpc_url_fn).await
            }
            Err(e) => {
                log::error!("Failed to connect: {:?}", e);
                self.status.set(ConnectionStatus::Disconnected);
                self.error.set(Some(e.clone()));
                Err(e)
            }
        }
    }

    /// Attempt silent reconnection (for auto-reconnect)
    pub async fn reconnect<F>(&self, connector: Arc<dyn AccountConnector>, rpc_url_fn: F) -> Result<(), AccountError>
    where
        F: Fn(u64) -> Option<String>,
    {
        log::info!("Attempting silent reconnection to: {}", connector.metadata().name);
        self.status.set(ConnectionStatus::Reconnecting);
        self.error.set(None);

        match connector.reconnect().await {
            Ok(address) => {
                self.finalize_connection(connector, address, &rpc_url_fn).await
            }
            Err(e) => {
                log::debug!("Silent reconnection failed: {:?}", e);
                self.status.set(ConnectionStatus::Disconnected);
                // Don't set error for silent reconnection failures
                Err(e)
            }
        }
    }

    /// Finalize connection after successful connect/reconnect
    async fn finalize_connection<F>(
        &self,
        connector: Arc<dyn AccountConnector>,
        address: Address,
        rpc_url_fn: &F,
    ) -> Result<(), AccountError>
    where
        F: Fn(u64) -> Option<String>,
    {
        log::info!("Successfully connected: {:?}", address);

        // Get current chain ID from wallet
        let chain_id = connector.chain_id().await?;

        // Get RPC URL for this chain
        let rpc_url = rpc_url_fn(chain_id)
            .ok_or_else(|| AccountError::NoRpcConfigured { chain_id })?;

        log::info!("Using RPC URL: {} for chain {}", rpc_url, chain_id);

        // Create provider with WalletLayer + HTTP transport
        let wallet_layer = connector.wallet_layer();
        let url: reqwest::Url = rpc_url.parse()
            .map_err(|e| AccountError::provider(format!("Invalid RPC URL: {}", e)))?;
        let provider = ProviderBuilder::new()
            .layer(wallet_layer)
            .connect_http(url);

        // Wrap in Arc for Leptos signals
        let provider: AccountProvider = Arc::new(provider);

        // Update all state
        self.address.set(Some(address));
        self.chain_id.set(Some(chain_id));
        self.connector_id.set(Some(connector.metadata().id));
        self.connector.set(Some(connector));
        self.provider.set(Some(provider));
        self.status.set(ConnectionStatus::Connected);

        // TODO: Event listeners should be managed by the connector itself
        // and exposed via callbacks or signals

        log::info!("Connection successful");
        Ok(())
    }

    /// Disconnect from the current account
    pub async fn disconnect(&self) -> Result<(), AccountError> {
        log::info!("Disconnecting");

        // Call connector's disconnect if available
        if let Some(connector) = self.connector.get_untracked() {
            let _ = connector.disconnect().await;
        }

        // Clear all state
        self.address.set(None);
        self.chain_id.set(None);
        self.connector_id.set(None);
        self.connector.set(None);
        self.provider.set(None);
        self.error.set(None);
        self.status.set(ConnectionStatus::Disconnected);

        Ok(())
    }
}

/// Provide account state to the component tree
pub fn provide_account_state(state: AccountState) {
    provide_context(state);
}

/// Access account state from any component
///
/// Panics if called outside of a NexumKitProvider.
pub fn account_state() -> AccountState {
    expect_context::<AccountState>()
}
