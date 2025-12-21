//! Account state management

use std::sync::Arc;

use alloy::primitives::Address;
use alloy::providers::{Provider, ProviderBuilder};
use alloy_chains::Chain;
use leptos::prelude::*;

use crate::account::AccountConnector;
use crate::config::{AccountError, Storage, storage_keys};
use lattice_core::provider::{CacheLayer, DeduplicationProviderLayer};
use lattice_core::DynProvider;

/// Connection status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionStatus {
    Disconnected,
    Connecting,
    Reconnecting,
    Connected,
}

/// Provider type - uses DynProvider for compatibility with lattice-leptos.
pub type AccountProvider = DynProvider;

/// Account state - manages wallet connection lifecycle.
///
/// Uses Leptos signals for fine-grained reactivity. This struct is Copy
/// since all fields are signals or stored values.
#[derive(Clone, Copy)]
pub struct AccountState {
    pub status: RwSignal<ConnectionStatus>,
    pub address: RwSignal<Option<Address>>,
    pub chain: RwSignal<Option<Chain>>,
    pub connector: RwSignal<Option<Arc<dyn AccountConnector>>>,
    pub provider: RwSignal<Option<AccountProvider>>,
    pub error: RwSignal<Option<AccountError>>,
    /// Cache layer for caching immutable RPC responses.
    cache_layer: StoredValue<CacheLayer>,
    /// Deduplication layer for fan-out of in-flight requests.
    dedup_layer: StoredValue<DeduplicationProviderLayer>,
}

impl Default for AccountState {
    fn default() -> Self {
        Self::new()
    }
}

/// Default cache size for RPC responses (1000 items).
const DEFAULT_CACHE_SIZE: u32 = 1000;

impl AccountState {
    /// Create a new account state with default settings.
    pub fn new() -> Self {
        Self::with_cache_size(DEFAULT_CACHE_SIZE)
    }

    /// Create a new account state with a custom cache size.
    pub fn with_cache_size(cache_size: u32) -> Self {
        Self {
            status: RwSignal::new(ConnectionStatus::Disconnected),
            address: RwSignal::new(None),
            chain: RwSignal::new(None),
            connector: RwSignal::new(None),
            provider: RwSignal::new(None),
            error: RwSignal::new(None),
            cache_layer: StoredValue::new(CacheLayer::new(cache_size)),
            dedup_layer: StoredValue::new(DeduplicationProviderLayer::new()),
        }
    }

    /// Get the current connector's ID, if connected.
    pub fn connector_id(&self) -> Option<&'static str> {
        self.connector.get().map(|c| c.metadata().id)
    }

    pub fn get_provider(&self) -> Option<AccountProvider> {
        self.provider.get()
    }

    pub fn is_connected(&self) -> bool {
        matches!(self.status.get(), ConnectionStatus::Connected)
    }

    pub fn is_connecting(&self) -> bool {
        matches!(self.status.get(), ConnectionStatus::Connecting)
    }

    pub fn is_reconnecting(&self) -> bool {
        matches!(self.status.get(), ConnectionStatus::Reconnecting)
    }

    /// Connect to an account via a connector.
    pub async fn connect<C, F, S>(
        &self,
        connector: Arc<C>,
        rpc_url_fn: F,
        storage: Option<&S>,
    ) -> Result<(), AccountError>
    where
        C: AccountConnector + 'static,
        F: Fn(Chain) -> Option<String> + Clone + 'static,
        S: Storage + ?Sized,
    {
        if self.status.get_untracked() == ConnectionStatus::Connecting {
            tracing::warn!("Connection already in progress");
            return Err(AccountError::PendingRequest);
        }

        if self.status.get_untracked() == ConnectionStatus::Connected {
            if let Some(current) = self.connector.get_untracked() {
                if current.metadata().id == connector.metadata().id {
                    tracing::info!("Already connected to {}", connector.metadata().name);
                    return Ok(());
                }
            }
        }

        tracing::info!("Connecting to: {}", connector.metadata().name);
        self.status.set(ConnectionStatus::Connecting);
        self.error.set(None);

        match connector.connect().await {
            Ok(address) => self.finalize_connection(connector, address, rpc_url_fn, storage).await,
            Err(e) => {
                tracing::error!("Failed to connect: {:?}", e);
                self.status.set(ConnectionStatus::Disconnected);
                self.error.set(Some(e.clone()));
                Err(e)
            }
        }
    }

    /// Attempt silent reconnection (for auto-reconnect).
    pub async fn reconnect<C, F, S>(
        &self,
        connector: Arc<C>,
        rpc_url_fn: F,
        storage: Option<&S>,
    ) -> Result<(), AccountError>
    where
        C: AccountConnector + 'static,
        F: Fn(Chain) -> Option<String> + Clone + 'static,
        S: Storage + ?Sized,
    {
        tracing::info!("Attempting silent reconnection to: {}", connector.metadata().name);
        self.status.set(ConnectionStatus::Reconnecting);
        self.error.set(None);

        match connector.reconnect().await {
            Ok(address) => self.finalize_connection(connector, address, rpc_url_fn, storage).await,
            Err(e) => {
                tracing::debug!("Silent reconnection failed: {:?}", e);
                self.status.set(ConnectionStatus::Disconnected);
                // Clear stored connector on failed reconnect
                if let Some(storage) = storage {
                    storage.remove(storage_keys::LAST_CONNECTOR);
                }
                Err(e)
            }
        }
    }

    /// Attempt silent reconnection with a dynamic connector (for auto-reconnect from config).
    ///
    /// This is the same as `reconnect` but accepts `Arc<dyn AccountConnector>` directly.
    pub async fn reconnect_dyn<F, S>(
        &self,
        connector: Arc<dyn AccountConnector>,
        rpc_url_fn: F,
        storage: Option<&S>,
    ) -> Result<(), AccountError>
    where
        F: Fn(Chain) -> Option<String> + Clone + 'static,
        S: Storage + ?Sized,
    {
        tracing::info!("Attempting silent reconnection to: {}", connector.metadata().name);
        self.status.set(ConnectionStatus::Reconnecting);
        self.error.set(None);

        match connector.reconnect().await {
            Ok(address) => self.finalize_connection_dyn(connector, address, rpc_url_fn, storage).await,
            Err(e) => {
                tracing::debug!("Silent reconnection failed: {:?}", e);
                self.status.set(ConnectionStatus::Disconnected);
                // Clear stored connector on failed reconnect
                if let Some(storage) = storage {
                    storage.remove(storage_keys::LAST_CONNECTOR);
                }
                Err(e)
            }
        }
    }

    async fn finalize_connection<C, F, S>(
        &self,
        connector: Arc<C>,
        address: Address,
        rpc_url_fn: F,
        storage: Option<&S>,
    ) -> Result<(), AccountError>
    where
        C: AccountConnector + 'static,
        F: Fn(Chain) -> Option<String> + Clone + 'static,
        S: Storage + ?Sized,
    {
        tracing::info!("Connected: {:?}", address);

        let chain = connector.chain().await?;

        let rpc_url = rpc_url_fn(chain)
            .ok_or_else(|| AccountError::NoRpcConfigured { chain_id: chain.id() })?;

        tracing::info!("Using RPC: {} for {:?}", rpc_url, chain);

        let wallet_layer = connector.wallet_layer();
        let url: reqwest::Url = rpc_url
            .parse()
            .map_err(|e| AccountError::provider(format!("Invalid RPC URL: {}", e)))?;

        // Build provider with caching and deduplication layers
        let cache_layer = self.cache_layer.get_value();
        let dedup_layer = self.dedup_layer.get_value();
        let provider = ProviderBuilder::new()
            .layer(dedup_layer)
            .layer(cache_layer)
            .layer(wallet_layer)
            .connect_http(url)
            .erased();

        // Set up EIP-1193 event listeners
        self.setup_event_listeners(&connector, rpc_url_fn);

        // Persist connector ID for auto-reconnect
        let connector_id = connector.metadata().id;
        if let Some(storage) = storage {
            storage.set(storage_keys::LAST_CONNECTOR, connector_id);
            tracing::debug!("Saved last connector: {}", connector_id);
        }

        // Update state
        self.address.set(Some(address));
        self.chain.set(Some(chain));
        self.connector.set(Some(connector));
        self.provider.set(Some(provider));
        self.status.set(ConnectionStatus::Connected);

        tracing::info!("Connection successful");
        Ok(())
    }

    async fn finalize_connection_dyn<F, S>(
        &self,
        connector: Arc<dyn AccountConnector>,
        address: Address,
        rpc_url_fn: F,
        storage: Option<&S>,
    ) -> Result<(), AccountError>
    where
        F: Fn(Chain) -> Option<String> + Clone + 'static,
        S: Storage + ?Sized,
    {
        tracing::info!("Connected: {:?}", address);

        let chain = connector.chain().await?;

        let rpc_url = rpc_url_fn(chain)
            .ok_or_else(|| AccountError::NoRpcConfigured { chain_id: chain.id() })?;

        tracing::info!("Using RPC: {} for {:?}", rpc_url, chain);

        let wallet_layer = connector.wallet_layer();
        let url: reqwest::Url = rpc_url
            .parse()
            .map_err(|e| AccountError::provider(format!("Invalid RPC URL: {}", e)))?;

        // Build provider with caching and deduplication layers
        let cache_layer = self.cache_layer.get_value();
        let dedup_layer = self.dedup_layer.get_value();
        let provider = ProviderBuilder::new()
            .layer(dedup_layer)
            .layer(cache_layer)
            .layer(wallet_layer)
            .connect_http(url)
            .erased();

        // Set up EIP-1193 event listeners
        self.setup_event_listeners_dyn(&connector, rpc_url_fn);

        // Persist connector ID for auto-reconnect
        let connector_id = connector.metadata().id;
        if let Some(storage) = storage {
            storage.set(storage_keys::LAST_CONNECTOR, connector_id);
            tracing::debug!("Saved last connector: {}", connector_id);
        }

        // Update state
        self.address.set(Some(address));
        self.chain.set(Some(chain));
        self.connector.set(Some(connector));
        self.provider.set(Some(provider));
        self.status.set(ConnectionStatus::Connected);

        tracing::info!("Connection successful");
        Ok(())
    }

    fn setup_event_listeners<C, F>(&self, connector: &Arc<C>, rpc_url_fn: F)
    where
        C: AccountConnector + 'static,
        F: Fn(Chain) -> Option<String> + Clone + 'static,
    {
        // Capture signals and layers for use in callbacks
        let address_signal = self.address;
        let chain_signal = self.chain;
        let status_signal = self.status;
        let provider_signal = self.provider;
        let connector_signal = self.connector;
        let cache_layer = self.cache_layer.get_value();
        let dedup_layer = self.dedup_layer.get_value();

        // Account changes
        connector.on_accounts_changed(Box::new(move |accounts| {
            tracing::info!("Accounts changed: {:?}", accounts);
            if let Some(addr) = accounts.first() {
                address_signal.set(Some(*addr));
            } else {
                // No accounts = disconnected
                tracing::info!("No accounts, disconnecting");
                address_signal.set(None);
                chain_signal.set(None);
                connector_signal.set(None);
                provider_signal.set(None);
                status_signal.set(ConnectionStatus::Disconnected);
            }
        }));

        // Chain changes - need to rebuild provider with new RPC
        let connector_for_chain = connector.clone();
        let rpc_url_fn_clone = rpc_url_fn.clone();
        connector.on_chain_changed(Box::new(move |chain| {
            tracing::info!("Chain changed: {:?}", chain);
            chain_signal.set(Some(chain));

            // Rebuild provider for new chain with caching and deduplication layers
            if let Some(rpc_url) = rpc_url_fn_clone(chain) {
                if let Ok(url) = rpc_url.parse::<reqwest::Url>() {
                    let wallet_layer = connector_for_chain.wallet_layer();
                    let new_provider = ProviderBuilder::new()
                        .layer(dedup_layer.clone())
                        .layer(cache_layer.clone())
                        .layer(wallet_layer)
                        .connect_http(url)
                        .erased();
                    provider_signal.set(Some(new_provider));
                    tracing::info!("Provider rebuilt for chain {:?}", chain);
                }
            } else {
                tracing::warn!("No RPC URL configured for chain {:?}", chain);
            }
        }));

        // Disconnect event
        connector.on_disconnect(Box::new(move |info| {
            tracing::info!(
                "Disconnect event: {} (code: {:?})",
                info.message.as_deref().unwrap_or("unknown"),
                info.code
            );
            address_signal.set(None);
            chain_signal.set(None);
            connector_signal.set(None);
            provider_signal.set(None);
            status_signal.set(ConnectionStatus::Disconnected);
        }));

        // Connect event (reconnection)
        let chain_signal_connect = self.chain;
        connector.on_connect(Box::new(move |info| {
            tracing::info!("Connect event: {:?}", info.chain);
            chain_signal_connect.set(Some(info.chain));
        }));
    }

    fn setup_event_listeners_dyn<F>(&self, connector: &Arc<dyn AccountConnector>, rpc_url_fn: F)
    where
        F: Fn(Chain) -> Option<String> + Clone + 'static,
    {
        // Capture signals and layers for use in callbacks
        let address_signal = self.address;
        let chain_signal = self.chain;
        let status_signal = self.status;
        let provider_signal = self.provider;
        let connector_signal = self.connector;
        let cache_layer = self.cache_layer.get_value();
        let dedup_layer = self.dedup_layer.get_value();

        // Account changes
        connector.on_accounts_changed(Box::new(move |accounts| {
            tracing::info!("Accounts changed: {:?}", accounts);
            if let Some(addr) = accounts.first() {
                address_signal.set(Some(*addr));
            } else {
                // No accounts = disconnected
                tracing::info!("No accounts, disconnecting");
                address_signal.set(None);
                chain_signal.set(None);
                connector_signal.set(None);
                provider_signal.set(None);
                status_signal.set(ConnectionStatus::Disconnected);
            }
        }));

        // Chain changes - need to rebuild provider with new RPC
        let connector_for_chain = connector.clone();
        let rpc_url_fn_clone = rpc_url_fn.clone();
        connector.on_chain_changed(Box::new(move |chain| {
            tracing::info!("Chain changed: {:?}", chain);
            chain_signal.set(Some(chain));

            // Rebuild provider for new chain with caching and deduplication layers
            if let Some(rpc_url) = rpc_url_fn_clone(chain) {
                if let Ok(url) = rpc_url.parse::<reqwest::Url>() {
                    let wallet_layer = connector_for_chain.wallet_layer();
                    let new_provider = ProviderBuilder::new()
                        .layer(dedup_layer.clone())
                        .layer(cache_layer.clone())
                        .layer(wallet_layer)
                        .connect_http(url)
                        .erased();
                    provider_signal.set(Some(new_provider));
                    tracing::info!("Provider rebuilt for chain {:?}", chain);
                }
            } else {
                tracing::warn!("No RPC URL configured for chain {:?}", chain);
            }
        }));

        // Disconnect event
        connector.on_disconnect(Box::new(move |info| {
            tracing::info!(
                "Disconnect event: {} (code: {:?})",
                info.message.as_deref().unwrap_or("unknown"),
                info.code
            );
            address_signal.set(None);
            chain_signal.set(None);
            connector_signal.set(None);
            provider_signal.set(None);
            status_signal.set(ConnectionStatus::Disconnected);
        }));

        // Connect event (reconnection)
        let chain_signal_connect = self.chain;
        connector.on_connect(Box::new(move |info| {
            tracing::info!("Connect event: {:?}", info.chain);
            chain_signal_connect.set(Some(info.chain));
        }));
    }

    /// Disconnect from the current account.
    ///
    /// If storage is provided, clears the stored connector ID to prevent auto-reconnect.
    pub async fn disconnect<S>(&self, storage: Option<&S>) -> Result<(), AccountError>
    where
        S: Storage + ?Sized,
    {
        tracing::info!("Disconnecting");

        if let Some(connector) = self.connector.get_untracked() {
            let _ = connector.disconnect().await;
        }

        // Clear stored connector to prevent auto-reconnect
        if let Some(storage) = storage {
            storage.remove(storage_keys::LAST_CONNECTOR);
            tracing::debug!("Cleared stored connector");
        }

        self.address.set(None);
        self.chain.set(None);
        self.connector.set(None);
        self.provider.set(None);
        self.error.set(None);
        self.status.set(ConnectionStatus::Disconnected);

        Ok(())
    }
}

pub fn provide_account_state(state: AccountState) {
    provide_context(state);
}

pub fn account_state() -> AccountState {
    expect_context::<AccountState>()
}
