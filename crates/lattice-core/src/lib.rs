//! Framework-agnostic Ethereum data access library.
//!
//! Lattice-core provides:
//! - [`state`]: Connection status, errors, and wallet state trait
//! - [`auth`]: SIWE authentication types and adapter trait
//! - [`config`]: Chain and lattice configuration
//! - [`connector`]: Wallet connector traits
//! - [`storage`]: Persistence traits
//! - [`queries`]: Query definitions for Ethereum data
//! - [`provider`]: Provider layers for caching and deduplication
//! - [`EthQueryKey`]: Standard query keys for caching
//!
//! Framework crates (like `lattice-leptos`) provide reactive implementations.

mod query_key;
pub mod auth;
pub mod config;
pub mod connector;
pub mod provider;
pub mod queries;
pub mod state;
pub mod storage;

pub use query_key::{EthQueryKey, EthQueryCacheExt, EthQueryCache, CacheBlockId};
pub use queries::EthQuery;
pub use queries::contract::{ContractCallArgs, RawContractCallArgs};
pub use queries::{BalanceArgs, BlockArgs, BlockTransactionCountArgs, BytecodeArgs, EnsTextArgs, EstimateGasArgs, FeeHistoryArgs, ProofArgs, ReadContractsArgs, StorageAtArgs, TransactionCountArgs};

// Re-export state types
pub use state::{ConnectionStatus, LatticeError, AccountState};

// Re-export auth types
pub use auth::{AuthenticationStatus, AuthenticationAdapter, CreateMessageArgs, AuthError, SiweMessage};

// Re-export config types
pub use config::{ChainConfig, LatticeConfig, LatticeConfigBuilder};

// Re-export alloy types that consumers will commonly need
pub use alloy::primitives::{Address, Bytes, U256, B256};
pub use alloy::providers::{Provider, DynProvider};
pub use alloy::rpc::types::{Block, BlockId, BlockNumberOrTag, BlockTransactionsKind};
pub use alloy_chains::Chain;

// Re-export lattice-query for convenience
pub use lattice_query::{QueryCache, QueryOptions, CacheEntry, QueryError};

// Re-export provider layers
pub use provider::{CacheLayer, CacheProvider, SharedCache};
pub use provider::{DeduplicationProviderLayer, DeduplicationProvider};

// Re-export storage types
pub use storage::{LocalStorage, Storage, StorageExt, storage_keys};

// Re-export connector types
pub use connector::{
    Connector, ConnectorMetadata, ConnectorLifecycle, ConnectorEvents, IntoAlloyProvider,
    ConnectorInfo, ConnectorMethod, ConnectInfo, DisconnectInfo, DownloadUrls,
    // EIP-1193
    Eip1193Connector, Eip1193Events, InjectedProvider, ProviderFlag,
    get_injected_provider, has_provider_flag, is_metamask,
    // EIP-6963
    setup_eip6963_discovery, Eip6963Connector, EIP6963Provider, EIP6963ProviderInfo,
    // EIP-3326/3085
    Eip3326SwitchChain, Eip3085AddChain, SwitchOrAddChain,
    // Connectors
    MetaMaskConnector,
    // Connector state
    ConnectorState, RpcUrlResolver, StateChangeCallback,
};
