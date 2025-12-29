//! LatticeProvider component and reactive wallet state.
//!
//! This module provides the Leptos-specific reactive wrapper around
//! lattice-core's framework-agnostic `ConnectorState`.

use std::sync::Arc;

use leptos::prelude::*;

use lattice_core::{
    ConnectionStatus, LatticeError, LatticeConfig, Connector,
    DynProvider, EthQueryCache, EthQueryCacheExt, AccountState,
    ConnectorState, LocalStorage,
};
use alloy::primitives::Address;
use alloy_chains::Chain;
use alloy_eip1193::{Eip1193, Eip1193Signer};

/// Leptos-specific wallet state with reactive signals.
///
/// Wraps `ConnectorState` from lattice-core and provides reactive signals
/// that automatically update when the underlying state changes.
#[derive(Clone)]
pub struct LatticeState {
    /// The underlying framework-agnostic connector state.
    inner: Arc<ConnectorState>,
    /// Reactive signals that mirror the ConnectorState.
    pub status: RwSignal<ConnectionStatus>,
    pub address: RwSignal<Option<Address>>,
    pub chain: RwSignal<Option<Chain>>,
    pub provider: RwSignal<Option<DynProvider>>,
    pub error: RwSignal<Option<LatticeError>>,
}

impl LatticeState {
    /// Create a new LatticeState wrapping a ConnectorState.
    ///
    /// Subscribes to ConnectorState changes and syncs signals automatically.
    pub fn new() -> Self {
        let inner = Arc::new(ConnectorState::new());

        // Create signals with initial values from ConnectorState
        let status = RwSignal::new(inner.status());
        let address = RwSignal::new(inner.address());
        let chain = RwSignal::new(inner.chain());
        let provider = RwSignal::new(inner.provider());
        let error = RwSignal::new(inner.error());

        // Subscribe to ConnectorState changes and sync signals
        let status_signal = status;
        let address_signal = address;
        let chain_signal = chain;
        let provider_signal = provider;
        let error_signal = error;
        let inner_for_subscribe = inner.clone();

        inner.subscribe(Box::new(move || {
            // Sync all signals with current ConnectorState values
            status_signal.set(inner_for_subscribe.status());
            address_signal.set(inner_for_subscribe.address());
            chain_signal.set(inner_for_subscribe.chain());
            provider_signal.set(inner_for_subscribe.provider());
            error_signal.set(inner_for_subscribe.error());
        }));

        Self {
            inner,
            status,
            address,
            chain,
            provider,
            error,
        }
    }

    /// Create a new LatticeState with custom cache size.
    pub fn with_cache_size(cache_size: u32) -> Self {
        let inner = Arc::new(ConnectorState::with_cache_size(cache_size));

        let status = RwSignal::new(inner.status());
        let address = RwSignal::new(inner.address());
        let chain = RwSignal::new(inner.chain());
        let provider = RwSignal::new(inner.provider());
        let error = RwSignal::new(inner.error());

        let status_signal = status;
        let address_signal = address;
        let chain_signal = chain;
        let provider_signal = provider;
        let error_signal = error;
        let inner_for_subscribe = inner.clone();

        inner.subscribe(Box::new(move || {
            status_signal.set(inner_for_subscribe.status());
            address_signal.set(inner_for_subscribe.address());
            chain_signal.set(inner_for_subscribe.chain());
            provider_signal.set(inner_for_subscribe.provider());
            error_signal.set(inner_for_subscribe.error());
        }));

        Self {
            inner,
            status,
            address,
            chain,
            provider,
            error,
        }
    }

    /// Get the underlying ConnectorState.
    pub fn connector_state(&self) -> Arc<ConnectorState> {
        self.inner.clone()
    }

    /// Set the RPC URL resolver function.
    ///
    /// This function maps a Chain to its RPC URL.
    pub fn set_rpc_url_resolver<F>(&self, resolver: F)
    where
        F: Fn(Chain) -> Option<String> + Send + Sync + 'static,
    {
        self.inner.set_rpc_url_resolver(resolver);
    }

    /// Set the storage implementation for persistence.
    pub fn set_storage(&self, storage: Arc<dyn lattice_core::Storage>) {
        self.inner.set_storage(storage);
    }

    // --- Connection Methods ---

    /// Connect to an account via a connector.
    pub async fn connect(&self, connector: Arc<dyn Connector>) -> Result<(), LatticeError> {
        self.inner.clone().connect(connector).await
    }

    /// Attempt silent reconnection (for auto-reconnect).
    pub async fn reconnect(&self, connector: Arc<dyn Connector>) -> Result<(), LatticeError> {
        self.inner.clone().reconnect(connector).await
    }

    /// Disconnect from the current account.
    pub async fn disconnect(&self) -> Result<(), LatticeError> {
        self.inner.disconnect().await
    }

    /// Get the signer for message signing.
    ///
    /// Returns an `Eip1193Signer` that implements alloy's `Signer` trait.
    /// Use this for SIWE (Sign-In with Ethereum) authentication and other
    /// message signing operations.
    ///
    /// # Example
    ///
    /// ```ignore
    /// use alloy::signers::Signer;
    ///
    /// let signer = lattice.signer()?;
    /// let signature = signer.sign_message(b"Hello").await?;
    /// ```
    pub fn signer(&self) -> Option<Eip1193Signer> {
        self.inner.signer()
    }

    /// Get the EIP-1193 provider for direct RPC calls.
    ///
    /// Returns the connected wallet's EIP-1193 provider instance, which can be
    /// used for wallet-specific RPC calls like `wallet_switchEthereumChain`.
    ///
    /// Returns `None` if not connected.
    pub fn eip1193(&self) -> Option<Eip1193> {
        self.inner.eip1193()
    }

    // --- Reactive Helpers ---

    /// Check if connected (reactive).
    pub fn is_connected(&self) -> bool {
        self.status.get() == ConnectionStatus::Connected
    }

    /// Check if connecting (reactive).
    pub fn is_connecting(&self) -> bool {
        self.status.get() == ConnectionStatus::Connecting
    }

    /// Check if reconnecting (reactive).
    pub fn is_reconnecting(&self) -> bool {
        self.status.get() == ConnectionStatus::Reconnecting
    }

    /// Get address (untracked).
    pub fn get_address(&self) -> Option<Address> {
        self.address.get_untracked()
    }

    /// Get chain (untracked).
    pub fn get_chain(&self) -> Option<Chain> {
        self.chain.get_untracked()
    }

    /// Get chain ID (untracked).
    pub fn get_chain_id(&self) -> Option<u64> {
        self.chain.get_untracked().map(|c| c.id())
    }

    /// Get provider (untracked).
    pub fn get_provider(&self) -> Option<DynProvider> {
        self.provider.get_untracked()
    }

    /// Get current connector ID, if connected.
    pub fn connector_id(&self) -> Option<&'static str> {
        self.inner.connector_id()
    }

    /// Get current connector, if connected.
    pub fn connector(&self) -> Option<Arc<dyn Connector>> {
        self.inner.connector()
    }

    /// Reset to disconnected state.
    pub fn reset(&self) {
        self.status.set(ConnectionStatus::Disconnected);
        self.address.set(None);
        self.chain.set(None);
        self.provider.set(None);
        self.error.set(None);
    }

    /// Set error and optionally disconnect.
    pub fn set_error(&self, error: LatticeError, disconnect: bool) {
        self.error.set(Some(error));
        if disconnect {
            self.status.set(ConnectionStatus::Disconnected);
        }
    }

    /// Clear error.
    pub fn clear_error(&self) {
        self.error.set(None);
    }
}

impl Default for LatticeState {
    fn default() -> Self {
        Self::new()
    }
}

// Implement the core AccountState trait
impl AccountState for LatticeState {
    fn status(&self) -> ConnectionStatus {
        self.status.get_untracked()
    }

    fn address(&self) -> Option<Address> {
        self.address.get_untracked()
    }

    fn chain(&self) -> Option<Chain> {
        self.chain.get_untracked()
    }

    fn provider(&self) -> Option<DynProvider> {
        self.provider.get_untracked()
    }
}

/// Get LatticeState from context. Panics if no LatticeProvider in scope.
pub fn lattice_state() -> LatticeState {
    expect_context::<LatticeState>()
}

/// Try to get LatticeState from context.
pub fn try_lattice_state() -> Option<LatticeState> {
    use_context::<LatticeState>()
}

/// Get LatticeConfig from context.
pub fn lattice_config() -> LatticeConfig {
    expect_context::<StoredValue<LatticeConfig>>().get_value()
}

/// Get LatticeConfig StoredValue from context.
pub fn lattice_config_stored() -> StoredValue<LatticeConfig> {
    expect_context::<StoredValue<LatticeConfig>>()
}

/// Get the query cache from context.
pub fn eth_query_cache() -> EthQueryCache {
    expect_context::<EthQueryCache>()
}

/// Core provider component that provides wallet state and query cache.
#[component]
pub fn LatticeProvider(
    config: LatticeConfig,
    children: Children,
) -> impl IntoView {
    // Create LatticeState (wraps ConnectorState internally)
    let state = LatticeState::new();

    // Configure RPC URL resolver from config
    let chains = config.chains.clone();
    state.set_rpc_url_resolver(move |chain| {
        chains
            .iter()
            .find(|c| c.chain.id() == chain.id())
            .map(|c| c.rpc_url.clone())
    });

    // Configure storage with the storage prefix
    let storage = Arc::new(LocalStorage::new(&config.storage_prefix));
    state.set_storage(storage);

    // Provide state to context
    provide_context(state.clone());

    // Store config
    let config_stored = StoredValue::new(config);
    provide_context(config_stored);

    // Create and provide query cache
    let cache = EthQueryCache::new();
    provide_context(cache.clone());

    // Invalidate cache on chain/account changes
    Effect::new({
        let cache = cache.clone();
        move |_| {
            if let Some(chain_id) = state.chain.get().map(|c| c.id()) {
                cache.invalidate_chain(chain_id);
            }
            if let Some(address) = state.address.get() {
                cache.invalidate_address(address);
            }
        }
    });

    children()
}
