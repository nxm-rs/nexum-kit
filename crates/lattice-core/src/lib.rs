//! Framework-agnostic Ethereum data access library.
//!
//! Lattice-core provides:
//! - [`state`]: Connection status, errors, and wallet state trait
//! - [`config`]: Chain and lattice configuration
//! - [`queries`]: Query definitions for Ethereum data
//! - [`provider`]: Provider layers for caching and deduplication
//! - [`EthQueryKey`]: Standard query keys for caching
//!
//! Framework crates (like `lattice-leptos`) provide reactive implementations.

mod adapter;
mod query_key;
pub mod config;
pub mod provider;
pub mod queries;
pub mod state;

pub use adapter::LatticeAdapter;
pub use query_key::{EthQueryKey, EthQueryCacheExt, EthQueryCache};
pub use queries::EthQuery;
pub use queries::contract::{ContractCallArgs, RawContractCallArgs};

// Re-export state types
pub use state::{ConnectionStatus, LatticeError, AccountState};

// Re-export config types
pub use config::{ChainConfig, LatticeConfig, LatticeConfigBuilder};

// Re-export alloy types that consumers will commonly need
pub use alloy::primitives::{Address, Bytes, U256, B256};
pub use alloy::providers::{Provider, DynProvider};
pub use alloy_chains::Chain;

// Re-export lattice-query for convenience
pub use lattice_query::{QueryCache, QueryOptions, CacheEntry, QueryError};

// Re-export provider layers
pub use provider::{CacheLayer, CacheProvider, SharedCache};
pub use provider::{DeduplicationProviderLayer, DeduplicationProvider};
