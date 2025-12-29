//! Framework-agnostic connector state management.
//!
//! This module provides `ConnectorState`, which manages wallet connection lifecycle
//! without any framework-specific dependencies. Framework bindings (like lattice-leptos)
//! wrap this with reactive primitives.
//!
//! # Usage
//!
//! ```ignore
//! use std::sync::Arc;
//! use lattice_core::connector::ConnectorState;
//!
//! // Create state wrapped in Arc for shared ownership
//! let state = Arc::new(ConnectorState::new());
//!
//! // Subscribe to changes
//! state.subscribe(Box::new(|| {
//!     println!("State changed!");
//! }));
//!
//! // Connect (state is updated internally and subscribers notified)
//! state.clone().connect(connector).await?;
//! ```

use std::cell::RefCell;
use std::sync::Arc;

use alloy::primitives::Address;
use alloy::providers::{Provider, ProviderBuilder};
use alloy_chains::Chain;
use alloy_eip1193::{Eip1193, Eip1193Signer};

use super::{ConnectInfo, Connector, DisconnectInfo};
use crate::provider::{CacheLayer, DeduplicationProviderLayer};
use crate::state::{ConnectionStatus, LatticeError};
use crate::storage::{storage_keys, Storage};
use crate::DynProvider;

/// Callback type for state change notifications.
pub type StateChangeCallback = Box<dyn Fn()>;

/// RPC URL resolver function type.
pub type RpcUrlResolver = Arc<dyn Fn(Chain) -> Option<String>>;

/// Default cache size for RPC responses.
const DEFAULT_CACHE_SIZE: u32 = 1000;

/// Inner mutable state.
struct ConnectorStateInner {
    status: ConnectionStatus,
    address: Option<Address>,
    chain: Option<Chain>,
    connector: Option<Arc<dyn Connector>>,
    provider: Option<DynProvider>,
    eip1193: Option<Eip1193>,
    error: Option<LatticeError>,
}

impl Default for ConnectorStateInner {
    fn default() -> Self {
        Self {
            status: ConnectionStatus::Disconnected,
            address: None,
            chain: None,
            connector: None,
            provider: None,
            eip1193: None,
            error: None,
        }
    }
}

/// Framework-agnostic connector state.
///
/// Manages wallet connection lifecycle and notifies subscribers of state changes.
/// Framework bindings wrap this with reactive primitives (signals, atoms, etc.).
pub struct ConnectorState {
    inner: RefCell<ConnectorStateInner>,
    listeners: RefCell<Vec<StateChangeCallback>>,
    cache_layer: CacheLayer,
    dedup_layer: DeduplicationProviderLayer,
    rpc_url_resolver: RefCell<Option<RpcUrlResolver>>,
    storage: RefCell<Option<Arc<dyn Storage>>>,
}

impl ConnectorState {
    /// Create a new connector state with default cache size.
    pub fn new() -> Self {
        Self::with_cache_size(DEFAULT_CACHE_SIZE)
    }

    /// Create a new connector state with custom cache size.
    pub fn with_cache_size(cache_size: u32) -> Self {
        Self {
            inner: RefCell::new(ConnectorStateInner::default()),
            listeners: RefCell::new(Vec::new()),
            cache_layer: CacheLayer::new(cache_size),
            dedup_layer: DeduplicationProviderLayer::new(),
            rpc_url_resolver: RefCell::new(None),
            storage: RefCell::new(None),
        }
    }

    /// Set the RPC URL resolver function.
    pub fn set_rpc_url_resolver<F>(&self, resolver: F)
    where
        F: Fn(Chain) -> Option<String> + Send + Sync + 'static,
    {
        *self.rpc_url_resolver.borrow_mut() = Some(Arc::new(resolver));
    }

    /// Set the storage implementation.
    pub fn set_storage(&self, storage: Arc<dyn Storage>) {
        *self.storage.borrow_mut() = Some(storage);
    }

    /// Subscribe to state changes.
    ///
    /// The callback is invoked whenever any state field changes.
    /// Returns a subscription ID that can be used to unsubscribe.
    pub fn subscribe(&self, callback: StateChangeCallback) -> usize {
        let mut listeners = self.listeners.borrow_mut();
        let id = listeners.len();
        listeners.push(callback);
        id
    }

    /// Notify all subscribers of a state change.
    fn notify(&self) {
        for callback in self.listeners.borrow().iter() {
            callback();
        }
    }

    // --- Getters ---

    /// Get the current connection status.
    pub fn status(&self) -> ConnectionStatus {
        self.inner.borrow().status
    }

    /// Get the current address.
    pub fn address(&self) -> Option<Address> {
        self.inner.borrow().address
    }

    /// Get the current chain.
    pub fn chain(&self) -> Option<Chain> {
        self.inner.borrow().chain
    }

    /// Get the current connector.
    pub fn connector(&self) -> Option<Arc<dyn Connector>> {
        self.inner.borrow().connector.clone()
    }

    /// Get the current provider.
    pub fn provider(&self) -> Option<DynProvider> {
        self.inner.borrow().provider.clone()
    }

    /// Get the current error.
    pub fn error(&self) -> Option<LatticeError> {
        self.inner.borrow().error.clone()
    }

    /// Get the current signer for message signing.
    ///
    /// Returns the EIP-1193 signer that can be used with alloy's `Signer` trait
    /// for `personal_sign`, `eth_sign`, and `eth_signTypedData_v4`.
    ///
    /// The signer shares state with the stored `Eip1193` instance, so it
    /// automatically reflects address and chain changes.
    pub fn signer(&self) -> Option<Eip1193Signer> {
        self.inner
            .borrow()
            .eip1193
            .as_ref()
            .and_then(|e| e.signer().ok())
    }

    /// Get the current EIP-1193 provider.
    ///
    /// The provider maintains shared state for address and chain ID.
    pub fn eip1193(&self) -> Option<Eip1193> {
        self.inner.borrow().eip1193.clone()
    }

    /// Get the current connector's ID, if connected.
    pub fn connector_id(&self) -> Option<&'static str> {
        self.inner.borrow().connector.as_ref().map(|c| c.metadata().id)
    }

    /// Check if connected.
    pub fn is_connected(&self) -> bool {
        matches!(self.inner.borrow().status, ConnectionStatus::Connected)
    }

    /// Check if connecting.
    pub fn is_connecting(&self) -> bool {
        matches!(self.inner.borrow().status, ConnectionStatus::Connecting)
    }

    /// Check if reconnecting.
    pub fn is_reconnecting(&self) -> bool {
        matches!(self.inner.borrow().status, ConnectionStatus::Reconnecting)
    }

}

impl ConnectorState {
    // --- Connection Methods (take Arc<Self> for event listener setup) ---

    /// Connect to an account via a connector.
    ///
    /// Takes `Arc<Self>` to allow event listeners to capture a reference
    /// for updating state when wallet events occur.
    pub async fn connect(
        self: Arc<Self>,
        connector: Arc<dyn Connector>,
    ) -> Result<(), LatticeError> {
        // Check if already connecting
        if self.inner.borrow().status == ConnectionStatus::Connecting {
            tracing::warn!("Connection already in progress");
            return Err(LatticeError::PendingRequest);
        }

        // Check if already connected to this connector
        if self.inner.borrow().status == ConnectionStatus::Connected {
            if let Some(current) = &self.inner.borrow().connector {
                if current.metadata().id == connector.metadata().id {
                    tracing::info!("Already connected to {}", connector.metadata().name);
                    return Ok(());
                }
            }
        }

        tracing::info!("Connecting to: {}", connector.metadata().name);

        // Update status
        {
            let mut inner = self.inner.borrow_mut();
            inner.status = ConnectionStatus::Connecting;
            inner.error = None;
        }
        self.notify();

        // Attempt connection
        match connector.connect().await {
            Ok(address) => self.finalize_connection(connector, address).await,
            Err(e) => {
                tracing::error!("Failed to connect: {:?}", e);
                {
                    let mut inner = self.inner.borrow_mut();
                    inner.status = ConnectionStatus::Disconnected;
                    inner.error = Some(e.clone());
                }
                self.notify();
                Err(e)
            }
        }
    }

    /// Attempt silent reconnection (for auto-reconnect).
    ///
    /// Takes `Arc<Self>` to allow event listeners to capture a reference.
    pub async fn reconnect(
        self: Arc<Self>,
        connector: Arc<dyn Connector>,
    ) -> Result<(), LatticeError> {
        tracing::info!("Attempting silent reconnection to: {}", connector.metadata().name);

        {
            let mut inner = self.inner.borrow_mut();
            inner.status = ConnectionStatus::Reconnecting;
            inner.error = None;
        }
        self.notify();

        match connector.reconnect().await {
            Ok(address) => self.finalize_connection(connector, address).await,
            Err(e) => {
                tracing::debug!("Silent reconnection failed: {:?}", e);
                {
                    let mut inner = self.inner.borrow_mut();
                    inner.status = ConnectionStatus::Disconnected;
                }
                self.notify();

                // Clear stored connector on failed reconnect
                if let Some(storage) = self.storage.borrow().as_ref() {
                    storage.remove(storage_keys::LAST_CONNECTOR);
                }

                Err(e)
            }
        }
    }

    /// Finalize a successful connection.
    async fn finalize_connection(
        self: Arc<Self>,
        connector: Arc<dyn Connector>,
        address: Address,
    ) -> Result<(), LatticeError> {
        tracing::info!("Connected: {:?}", address);

        let chain = connector.chain().await?;

        let rpc_url = self
            .rpc_url_resolver
            .borrow()
            .as_ref()
            .and_then(|resolver| resolver(chain))
            .ok_or_else(|| LatticeError::NoRpcConfigured { chain_id: chain.id() })?;

        tracing::info!("Using RPC: {} for {:?}", rpc_url, chain);

        // Create EIP-1193 provider and set initial state
        let eip1193 = connector.eip1193();
        eip1193.set_address(address);
        eip1193.set_chain_id(chain.id());

        let url: reqwest::Url = rpc_url
            .parse()
            .map_err(|e| LatticeError::provider(format!("Invalid RPC URL: {}", e)))?;

        // Build provider with caching and deduplication layers
        // Clone eip1193 so we can store it separately
        let provider = ProviderBuilder::new()
            .layer(self.dedup_layer.clone())
            .layer(self.cache_layer.clone())
            .layer(eip1193.clone())
            .connect_http(url)
            .erased();

        // Set up event listeners (pass Arc<Self> so callbacks can update state)
        self.clone().setup_event_listeners(&connector, eip1193.clone());

        // Persist connector ID for auto-reconnect
        let connector_id = connector.metadata().id;
        if let Some(storage) = self.storage.borrow().as_ref() {
            storage.set(storage_keys::LAST_CONNECTOR, connector_id);
            tracing::debug!("Saved last connector: {}", connector_id);
        }

        // Update state
        {
            let mut inner = self.inner.borrow_mut();
            inner.address = Some(address);
            inner.chain = Some(chain);
            inner.connector = Some(connector);
            inner.provider = Some(provider);
            inner.eip1193 = Some(eip1193);
            inner.status = ConnectionStatus::Connected;
        }
        self.notify();

        tracing::info!("Connection successful");
        Ok(())
    }

    /// Disconnect from the current account.
    pub async fn disconnect(&self) -> Result<(), LatticeError> {
        tracing::info!("Disconnecting");

        // Call disconnect on connector
        if let Some(connector) = self.inner.borrow().connector.clone() {
            let _ = connector.disconnect().await;
        }

        // Clear stored connector to prevent auto-reconnect
        if let Some(storage) = self.storage.borrow().as_ref() {
            storage.remove(storage_keys::LAST_CONNECTOR);
            tracing::debug!("Cleared stored connector");
        }

        // Clear state
        {
            let mut inner = self.inner.borrow_mut();
            inner.address = None;
            inner.chain = None;
            inner.connector = None;
            inner.provider = None;
            inner.eip1193 = None;
            inner.error = None;
            inner.status = ConnectionStatus::Disconnected;
        }
        self.notify();

        Ok(())
    }

    /// Set up event listeners on the connector.
    fn setup_event_listeners(self: Arc<Self>, connector: &Arc<dyn Connector>, eip1193: Eip1193) {
        let cache_layer = self.cache_layer.clone();
        let dedup_layer = self.dedup_layer.clone();

        // Account changes - update both ConnectorState and Eip1193 shared state
        let state = self.clone();
        let eip1193_for_accounts = eip1193.clone();
        connector.on_accounts_changed(Box::new(move |accounts| {
            tracing::info!("Accounts changed: {:?}", accounts);
            if let Some(addr) = accounts.first() {
                // Update Eip1193 shared state (signer will see this)
                eip1193_for_accounts.set_address(*addr);
                state.inner.borrow_mut().address = Some(*addr);
                state.notify();
            } else {
                // No accounts = disconnected (eip1193 will be dropped with state)
                tracing::info!("No accounts, disconnecting");
                let mut inner = state.inner.borrow_mut();
                inner.address = None;
                inner.chain = None;
                inner.connector = None;
                inner.provider = None;
                inner.eip1193 = None;
                inner.status = ConnectionStatus::Disconnected;
                drop(inner);
                state.notify();
            }
        }));

        // Chain changes - update Eip1193 state and rebuild provider with new RPC
        let state = self.clone();
        let eip1193_for_chain = eip1193.clone();
        connector.on_chain_changed(Box::new(move |chain| {
            tracing::info!("Chain changed: {:?}", chain);

            // Update Eip1193 shared state (signer will see this)
            eip1193_for_chain.set_chain_id(chain.id());
            state.inner.borrow_mut().chain = Some(chain);

            // Rebuild provider for new chain
            let rpc_url = state
                .rpc_url_resolver
                .borrow()
                .as_ref()
                .and_then(|resolver| resolver(chain));

            if let Some(rpc_url) = rpc_url {
                if let Ok(url) = rpc_url.parse::<reqwest::Url>() {
                    // Use the same eip1193 instance to maintain shared state
                    let new_provider = ProviderBuilder::new()
                        .layer(dedup_layer.clone())
                        .layer(cache_layer.clone())
                        .layer(eip1193_for_chain.clone())
                        .connect_http(url)
                        .erased();
                    state.inner.borrow_mut().provider = Some(new_provider);
                    tracing::info!("Provider rebuilt for chain {:?}", chain);
                }
            } else {
                tracing::warn!("No RPC URL configured for chain {:?}", chain);
            }

            state.notify();
        }));

        // Disconnect event (eip1193 will be dropped with state)
        let state = self.clone();
        connector.on_disconnect(Box::new(move |info: DisconnectInfo| {
            tracing::info!(
                "Disconnect event: {} (code: {:?})",
                info.message.as_deref().unwrap_or("unknown"),
                info.code
            );
            {
                let mut inner = state.inner.borrow_mut();
                inner.address = None;
                inner.chain = None;
                inner.connector = None;
                inner.provider = None;
                inner.eip1193 = None;
                inner.status = ConnectionStatus::Disconnected;
            }
            state.notify();
        }));

        // Connect event (reconnection)
        let state = self.clone();
        let eip1193_for_connect = eip1193;
        connector.on_connect(Box::new(move |info: ConnectInfo| {
            tracing::info!("Connect event: {:?}", info.chain);
            // Update Eip1193 shared state
            eip1193_for_connect.set_chain_id(info.chain.id());
            state.inner.borrow_mut().chain = Some(info.chain);
            state.notify();
        }));
    }
}

impl Default for ConnectorState {
    fn default() -> Self {
        Self::new()
    }
}

// WASM is single-threaded
unsafe impl Send for ConnectorState {}
unsafe impl Sync for ConnectorState {}
