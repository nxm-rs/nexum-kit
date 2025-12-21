//! LatticeProvider component and reactive wallet state.

use leptos::prelude::*;

use lattice_core::{
    ConnectionStatus, LatticeError, LatticeConfig,
    DynProvider, EthQueryCache, EthQueryCacheExt, AccountState,
};
use alloy::primitives::Address;
use alloy_chains::Chain;

/// Leptos-specific account state with reactive signals.
///
/// Implements the core `AccountState` trait.
#[derive(Clone, Copy)]
pub struct LatticeState {
    pub status: RwSignal<ConnectionStatus>,
    pub address: RwSignal<Option<Address>>,
    pub chain: RwSignal<Option<Chain>>,
    pub provider: RwSignal<Option<DynProvider>>,
    pub error: RwSignal<Option<LatticeError>>,
}

impl Default for LatticeState {
    fn default() -> Self {
        Self::new()
    }
}

impl LatticeState {
    pub fn new() -> Self {
        Self {
            status: RwSignal::new(ConnectionStatus::Disconnected),
            address: RwSignal::new(None),
            chain: RwSignal::new(None),
            provider: RwSignal::new(None),
            error: RwSignal::new(None),
        }
    }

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
    // Create and provide state
    let state = LatticeState::new();
    provide_context(state);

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
