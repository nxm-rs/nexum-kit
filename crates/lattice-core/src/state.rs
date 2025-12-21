//! Framework-agnostic state definitions.

use alloy::primitives::Address;
use alloy_chains::Chain;

use crate::DynProvider;

/// Connection status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConnectionStatus {
    #[default]
    Disconnected,
    Connecting,
    Reconnecting,
    Connected,
}

impl ConnectionStatus {
    pub fn is_connected(&self) -> bool {
        matches!(self, Self::Connected)
    }

    pub fn is_connecting(&self) -> bool {
        matches!(self, Self::Connecting)
    }

    pub fn is_reconnecting(&self) -> bool {
        matches!(self, Self::Reconnecting)
    }

    pub fn is_pending(&self) -> bool {
        matches!(self, Self::Connecting | Self::Reconnecting)
    }
}

/// Error type for lattice operations.
#[derive(Debug, Clone, thiserror::Error)]
pub enum LatticeError {
    #[error("User rejected the request")]
    UserRejected,

    #[error("Not connected to any wallet")]
    NotConnected,

    #[error("Connection already in progress")]
    PendingRequest,

    #[error("Wallet not installed: {name}")]
    NotInstalled { name: String },

    #[error("Chain not supported: {chain_id}")]
    ChainNotSupported { chain_id: u64 },

    #[error("No RPC configured for chain: {chain_id}")]
    NoRpcConfigured { chain_id: u64 },

    #[error("Provider error: {message}")]
    Provider { message: String },

    #[error("RPC error: {message}")]
    Rpc { message: String },

    #[error("Timeout")]
    Timeout,

    #[error("Unsupported chain: {0}")]
    UnsupportedChain(u64),

    #[error("{0}")]
    Custom(String),

    #[error("{0}")]
    Other(String),
}

impl LatticeError {
    pub fn provider(message: impl Into<String>) -> Self {
        Self::Provider { message: message.into() }
    }

    pub fn rpc(message: impl Into<String>) -> Self {
        Self::Rpc { message: message.into() }
    }
}

/// Trait for accessing account state in a framework-agnostic way.
///
/// Framework crates provide concrete implementations with reactive state.
pub trait AccountState: Clone + Send + Sync + 'static {
    /// Get current connection status.
    fn status(&self) -> ConnectionStatus;

    /// Get connected address.
    fn address(&self) -> Option<Address>;

    /// Get current chain.
    fn chain(&self) -> Option<Chain>;

    /// Get current chain ID.
    fn chain_id(&self) -> Option<u64> {
        self.chain().map(|c| c.id())
    }

    /// Get current provider.
    fn provider(&self) -> Option<DynProvider>;

    /// Check if connected.
    fn is_connected(&self) -> bool {
        self.status().is_connected()
    }

    /// Check if connecting.
    fn is_connecting(&self) -> bool {
        self.status().is_connecting()
    }

    /// Check if reconnecting.
    fn is_reconnecting(&self) -> bool {
        self.status().is_reconnecting()
    }
}
