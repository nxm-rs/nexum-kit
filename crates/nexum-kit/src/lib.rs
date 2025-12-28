//! NexumKit - Web3 wallet connection library for Leptos
//!
//! This library provides a set of components for connecting Ethereum wallets
//! in Leptos applications with a focus on CSR (client-side rendering).
//!
//! # Platform Support
//!
//! **This crate only supports wasm32 targets** as it interacts with browser-based
//! Ethereum wallet extensions via EIP-1193. Attempting to compile for non-WASM
//! targets will result in compilation errors.
//!
//! To use this crate, compile with:
//! ```bash
//! cargo build --target wasm32-unknown-unknown
//! ```

#![cfg(target_arch = "wasm32")]

// Module declarations
pub mod auth;
pub mod components;
pub mod config;
pub mod context;
pub mod state;
pub mod theme;
pub mod utils;
pub mod i18n;
pub mod prelude;

// Re-exports
pub use components::{
    ConnectButton,
    NexumKitProvider,
    ConnectModal,
    AccountModal,
    ChainModal,
};

pub use theme::{
    Theme, LightTheme, DarkTheme, MidnightTheme,
    ThemeProvider, ThemeContext, ThemeOptions, AccentColorPreset,
    BorderRadius, FontStack, OverlayBlur, theme,
};

// Context functions (idiomatic Rust API)
pub use context::{
    // Account state
    account, address, chain, chain_id,
    is_connected, is_connecting, is_reconnecting,
    connection_status,
    // Query functions
    balance, block_number, gas_price, transaction_count,
    transaction, transaction_receipt,
    read_contract, read_contract_raw,
    // ENS
    ens_name, ens_address, ens_avatar,
};

pub use state::{
    ModalState,
    TransactionStore,
    TransactionStatus,
    Transaction,
};

// Re-export from lattice crates for convenience
pub use lattice_leptos::{LatticeState, lattice_state};
pub use lattice_core::ConnectionStatus;

// Auth re-exports
pub use auth::{SiweBackend, HttpSiweBackend, SiweAdapter, SiweAdapterBuilder};
pub use lattice_leptos::{
    AuthenticationProvider, AuthContext, AuthenticationStatus, AuthenticationAdapter,
    CreateMessageArgs, AuthError, SiweMessage,
    auth_context, try_auth_context, auth_status, is_authenticated, is_auth_loading, is_unauthenticated, sign_in, sign_out,
};

pub use i18n::{
    Locale,
    use_i18n,
};

// Query cache re-exports
pub use lattice_query::{QueryCache, QueryKey, QueryError, QueryOptions, CacheEntry};
pub use lattice_leptos::{query, eth_query, eth_query_global, LeptosQueryState, QueryState, QueryStateExt, eth_query_cache};

// EIP-1193 re-exports
pub use alloy_eip1193::{
    Eip1193Transport,
    Eip1193Signer,
};

// Config re-exports
pub use config::{
    NexumKitConfig,
    NexumKitConfigBuilder,
    ChainConfig,
    ChainConfigBuilder,
    Currency,
    AppInfo,
    ConnectorGroup,
    Storage,
    LocalStorage,
    Chain,
    NamedChain,
    chains,
};

// Connector re-exports from lattice-core
pub use lattice_core::{
    LatticeError,
    Connector, ConnectorMetadata, ConnectorLifecycle, ConnectorEvents, IntoAlloyProvider,
    ConnectorInfo, ConnectorMethod, ConnectInfo, DisconnectInfo, DownloadUrls,
    Eip1193Connector, Eip1193Events, InjectedProvider, ProviderFlag,
    get_injected_provider, has_provider_flag, is_metamask,
    setup_eip6963_discovery, EIP6963Provider, EIP6963ProviderInfo,
    Eip3326SwitchChain, Eip3085AddChain, SwitchOrAddChain,
    MetaMaskConnector,
};
