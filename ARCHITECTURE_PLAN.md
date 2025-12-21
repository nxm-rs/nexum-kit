# NexumKit Architecture Plan: State Management & Provider Design

**Version:** 2.5
**Date:** 2025-12-21
**Status:** Implementation Complete (State Consolidation Complete)

---

## Table of Contents

1. [Executive Summary](#executive-summary)
2. [Current State Analysis](#current-state-analysis)
3. [RainbowKit Provider Architecture](#rainbowkit-provider-architecture)
4. [Proposed NexumKit Architecture](#proposed-nexumkit-architecture)
5. [Key Design Decisions](#key-design-decisions)
6. [Implementation Plan](#implementation-plan)
7. [Migration Path](#migration-path)
8. [RainbowKit Props Compatibility](#rainbowkit-props-compatibility)

---

## Executive Summary

This document outlines the state management and provider architecture for NexumKit, a Leptos-based account connection library. The goal is to create a clean, ergonomic API that provides a single source of truth for account state while being idiomatic to Rust/Leptos.

### Key Principles

1. **Single Source of Truth** - All account state flows from one central location
2. **Leptos-Native** - Use signals and context, not React patterns forced into Rust
3. **Minimal Boilerplate** - Simple setup without excessive provider nesting
4. **Type Safety** - Leverage Rust's type system for compile-time guarantees
5. **Flexibility** - Support various use cases (single chain, multi-chain, custom transports)
6. **Idiomatic Rust** - No "hooks" or "use_" prefixes; use standard Rust naming conventions

### Terminology

| React/RainbowKit | NexumKit (Rust) | Rationale |
|------------------|-----------------|-----------|
| Wallet | Account | An account signs transactions - whether hardware (Trezor, Ledger, Keycard) or software (keystores, browser extensions) |
| Hook (`useX`) | Context function (`x()`) | Leptos idiom - functions that access context |
| `useAccount()` | `account()` | Direct, idiomatic Rust |
| `useBalance()` | `balance()` | No prefix needed |
| `useChainId()` | `chain_id()` | Simple accessor |

---

## Current State Analysis

### Architecture (After Consolidation)

The state management is now properly layered across three crates:

```
┌─────────────────────────────────────────────────────────────────┐
│                         nexum-kit                               │
│  ┌─────────────────────────────────────────────────────────┐   │
│  │ NexumKitProvider                                         │   │
│  │ ├── Creates LatticeState (wraps ConnectorState)          │   │
│  │ ├── Configures RPC URLs from NexumKitConfig              │   │
│  │ ├── Configures Storage for persistence                   │   │
│  │ ├── Sets up auto-reconnect on mount                      │   │
│  │ ├── ModalState (UI-specific)                             │   │
│  │ ├── TransactionStore (UI-specific)                       │   │
│  │ ├── Theme CSS injection                                  │   │
│  │ └── i18n                                                 │   │
│  └─────────────────────────────────────────────────────────┘   │
│  UI Components: ConnectButton, ConnectModal, AccountModal, etc. │
└─────────────────────────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────┐
│                       lattice-leptos                            │
│  ┌─────────────────────────────────────────────────────────┐   │
│  │ LatticeState (Leptos-specific reactive wrapper)          │   │
│  │ ├── inner: Arc<ConnectorState>                           │   │
│  │ ├── status: RwSignal<ConnectionStatus>                   │   │
│  │ ├── address: RwSignal<Option<Address>>                   │   │
│  │ ├── chain: RwSignal<Option<Chain>>                       │   │
│  │ ├── provider: RwSignal<Option<DynProvider>>              │   │
│  │ └── error: RwSignal<Option<LatticeError>>                │   │
│  └─────────────────────────────────────────────────────────┘   │
│  Context functions: lattice_state(), balance(), ens_name(), etc.│
│  LeptosQueryState for reactive query results                    │
└─────────────────────────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────┐
│                        lattice-core                             │
│  ┌─────────────────────────────────────────────────────────┐   │
│  │ ConnectorState (framework-agnostic, WASM-assumed)        │   │
│  │ ├── status, address, chain, provider, error (internal)   │   │
│  │ ├── connect(connector) / reconnect(connector)            │   │
│  │ ├── disconnect()                                         │   │
│  │ ├── subscribe(callback) for state change notifications   │   │
│  │ ├── set_rpc_url_resolver(fn)                             │   │
│  │ └── set_storage(Arc<dyn Storage>)                        │   │
│  └─────────────────────────────────────────────────────────┘   │
│  Connector trait, EthQuery trait, EthQueryKey, Storage trait    │
└─────────────────────────────────────────────────────────────────┘
```

### Key Achievements

1. **Single Source of Truth** - `ConnectorState` in lattice-core owns all connection state
2. **Framework-agnostic core** - `lattice-core` has no Leptos dependency
3. **Reactive wrapper** - `LatticeState` syncs signals via `subscribe()` callback
4. **No duplicate state** - nexum-kit uses `lattice_state()`, no `AccountState` copy
5. **Auto-reconnect** - Persists connector ID, reconnects on page load
6. **Query caching** - Stale-while-revalidate via lattice-query
7. **ENS resolution** - Works without wallet connection (mainnet queries)

---

## RainbowKit Provider Architecture

### React/wagmi Stack

```tsx
// RainbowKit requires this nesting:
<WagmiProvider config={wagmiConfig}>
  <QueryClientProvider client={queryClient}>
    <RainbowKitProvider>
      <App />
    </RainbowKitProvider>
  </QueryClientProvider>
</WagmiProvider>
```

### Why This Structure?

| Provider | Purpose |
|----------|---------|
| **WagmiProvider** | Core wallet state, connectors, chain config, account management |
| **QueryClientProvider** | Async data caching (balances, ENS, contract reads) |
| **RainbowKitProvider** | UI state (modals, theme), wallet discovery, recent wallets |

### Key wagmi Concepts

1. **Config** - Created once with `getDefaultConfig()` or `createConfig()`
   - Chains array
   - Transports (RPC URLs per chain)
   - Connectors (wallet types)
   - SSR flag

2. **Hooks** - `useAccount()`, `useBalance()`, `useChainId()`, `useConnect()`, etc.
   - All read from wagmi's internal store
   - TanStack Query handles caching/refetching

3. **Connectors** - Abstraction over wallet types
   - Injected (MetaMask, etc.)
   - WalletConnect
   - Coinbase Wallet
   - Each has `connect()`, `disconnect()`, `getAccounts()`, etc.

---

## Proposed NexumKit Architecture

### Design Philosophy

**We don't need three nested providers.** Leptos signals are more powerful than React context:
- Signals are Copy (cheap to clone)
- Fine-grained reactivity (no re-render cascades)
- Can be composed without provider nesting

### Proposed Structure

```rust
// Simple, single-provider setup:
<NexumKitProvider config={config}>
    <App />
</NexumKitProvider>
```

### Core Types

```rust
/// Configuration for NexumKit - created once at app startup
pub struct NexumKitConfig {
    /// Chain configurations with RPC URLs
    pub chains: Vec<ChainConfig>,

    /// Account connectors to support
    pub connectors: Vec<ConnectorGroup>,

    /// App metadata for WalletConnect
    pub app_info: AppInfo,

    /// Initial chain ID (defaults to first in chains)
    pub initial_chain_id: Option<u64>,

    /// Auto-reconnect to last account on page load
    pub auto_reconnect: bool,

    /// Storage key prefix for localStorage
    pub storage_prefix: String,
}

/// Chain configuration
pub struct ChainConfig {
    pub id: u64,
    pub name: &'static str,
    pub rpc_url: String,
    pub native_currency: Currency,
    pub block_explorer: Option<String>,
    pub icon_url: Option<String>,
    pub testnet: bool,
}

/// App metadata for account connections
pub struct AppInfo {
    pub name: String,
    pub description: Option<String>,
    pub url: Option<String>,
    pub icon: Option<String>,
}

/// Grouped connectors for display (like RainbowKit)
pub struct ConnectorGroup {
    pub name: String,
    pub connectors: Vec<Box<dyn AccountConnector>>,
}
```

### State Architecture

```
NexumKitProvider
│
├── NexumKitConfig (provided as context)
│   └── Static configuration (chains, connectors, app info)
│
├── AccountState (central state - all signals)
│   ├── status: RwSignal<ConnectionStatus>
│   ├── address: RwSignal<Option<Address>>
│   ├── chain_id: RwSignal<Option<u64>>
│   ├── connector: RwSignal<Option<Arc<dyn AccountConnector>>>
│   ├── provider: RwSignal<Option<Arc<EIP1193Provider>>>
│   └── error: RwSignal<Option<AccountError>>
│
├── ModalState (UI state)
│   └── current: RwSignal<ModalType>
│
├── QueryCache (replaces TanStack Query)
│   ├── balances: HashMap<(Address, ChainId), CachedValue<U256>>
│   ├── ens_names: HashMap<Address, CachedValue<Option<String>>>
│   ├── ens_avatars: HashMap<Address, CachedValue<Option<String>>>
│   └── block_numbers: HashMap<ChainId, CachedValue<u64>>
│
├── TransactionStore (persistent)
│   └── transactions: HashMap<Address, Vec<Transaction>>
│
└── ThemeState
    ├── theme: RwSignal<Theme>
    └── options: RwSignal<ThemeOptions>
```

### Context Functions (Idiomatic Rust - No "Hooks")

```rust
/// Primary context function - returns full account context
pub fn account() -> AccountContext {
    AccountContext {
        // Connection state (read-only signals)
        address: Signal<Option<Address>>,
        chain_id: Signal<Option<u64>>,
        is_connected: Signal<bool>,
        is_connecting: Signal<bool>,
        is_reconnecting: Signal<bool>,

        // Actions
        connect: Callback<Arc<dyn AccountConnector>>,
        disconnect: Callback<()>,

        // Provider access
        provider: Signal<Option<Arc<EIP1193Provider>>>,

        // Error state
        error: Signal<Option<AccountError>>,
    }
}

/// Get current account address
pub fn address() -> Signal<Option<Address>> {
    expect_context::<AccountState>().address.into()
}

/// Get balance for an address (uses cache)
pub fn balance(address: impl Into<MaybeSignal<Option<Address>>>) -> BalanceResult;

/// Get ENS name for an address (uses cache)
pub fn ens_name(address: impl Into<MaybeSignal<Option<Address>>>) -> Signal<Option<String>>;

/// Get ENS avatar for an address (uses cache)
pub fn ens_avatar(address: impl Into<MaybeSignal<Option<Address>>>) -> Signal<Option<String>>;

/// Get current chain ID
pub fn chain_id() -> Signal<Option<u64>>;

/// Modal controls
pub fn connect_modal() -> ModalControls;
pub fn account_modal() -> ModalControls;
pub fn chain_modal() -> ModalControls;
```

### Account Connector Trait (Core)

The base trait contains only essential connection operations:

```rust
#[async_trait(?Send)]
pub trait AccountConnector: Debug {
    /// Unique identifier for this connector
    fn id(&self) -> &str;

    /// Display metadata (name, icon, etc.)
    fn metadata(&self) -> ConnectorMetadata;

    /// Check if account source is available (e.g., extension installed)
    fn is_installed(&self) -> bool;

    /// Get the raw EIP-1193 provider
    fn provider(&self) -> Option<EIP1193Provider>;

    /// Request connection - returns first account address
    async fn connect(&self) -> Result<Address, AccountError>;

    /// Attempt silent reconnection (for auto-reconnect)
    async fn reconnect(&self) -> Result<Address, AccountError>;

    /// Disconnect from the account
    async fn disconnect(&self) -> Result<(), AccountError>;

    /// Get all connected account addresses
    async fn accounts(&self) -> Result<Vec<Address>, AccountError>;

    /// Get current chain ID
    async fn chain_id(&self) -> Result<u64, AccountError>;
}
```

### Account Connector Extension Trait (Chain Operations)

Chain-related operations are in an extension trait:

```rust
/// Extension trait for chain operations
#[async_trait(?Send)]
pub trait AccountConnectorExt: AccountConnector {
    /// Request chain switch
    async fn switch_chain(&self, chain_id: u64) -> Result<(), AccountError> {
        // Default implementation using EIP-3326
        let provider = self.provider()
            .ok_or(AccountError::NotConnected)?;
        provider.request("wallet_switchEthereumChain", &[SwitchChainParams { chain_id }]).await
    }

    /// Add a new chain to the account source
    async fn add_chain(&self, chain: &ChainConfig) -> Result<(), AccountError> {
        // Default implementation using EIP-3085
        let provider = self.provider()
            .ok_or(AccountError::NotConnected)?;
        provider.request("wallet_addEthereumChain", &[chain.to_add_params()]).await
    }

    /// Switch to chain, adding it first if not present
    async fn switch_or_add_chain(&self, chain: &ChainConfig) -> Result<(), AccountError> {
        match self.switch_chain(chain.id).await {
            Ok(()) => Ok(()),
            Err(AccountError::ChainNotSupported { .. }) => {
                self.add_chain(chain).await?;
                self.switch_chain(chain.id).await
            }
            Err(e) => Err(e),
        }
    }
}

// Blanket implementation for all AccountConnector types
impl<T: AccountConnector> AccountConnectorExt for T {}
```

### Event Subscription Trait

Separate trait for event subscriptions (not all connectors support this):

```rust
/// Trait for connectors that support event subscriptions
pub trait AccountConnectorEvents: AccountConnector {
    /// Subscribe to account changes
    fn on_accounts_changed(&self, callback: impl Fn(Vec<Address>) + 'static);

    /// Subscribe to chain changes
    fn on_chain_changed(&self, callback: impl Fn(u64) + 'static);

    /// Subscribe to disconnect
    fn on_disconnect(&self, callback: impl Fn() + 'static);

    /// Remove all event listeners (for cleanup)
    fn remove_listeners(&self);
}
```

### Query Cache Design (Lattice Library)

The query cache is implemented in the **lattice** library stack, a framework-agnostic Rust library
inspired by wagmi's architecture. This enables nexum-kit to consume a clean data layer while also
allowing other Rust frameworks (Dioxus, Yew, native) to use the same core.

#### Crate Structure

```
crates/
  lattice-query/    # Framework-agnostic query cache with trait-based storage
  lattice-core/     # ConnectorState + Connector trait + EthQuery + Storage trait
  lattice-leptos/   # LatticeState (reactive wrapper) + context functions
  nexum-kit/        # UI kit: ConnectButton, modals, NexumKitProvider (no state duplication)
  alloy-eip1193/    # EIP-1193 provider for browser wallets
```

#### Dependency Graph

```
                         alloy
                           │
        ┌──────────────────┼──────────────────┐
        ▼                  ▼                  ▼
  lattice-query      lattice-core       alloy-eip1193
        │                  │                  │
        └────────┬─────────┘                  │
                 ▼                            │
           lattice-leptos ◄───────────────────┘
                 │
        ┌────────┴────────┐
        ▼                 ▼
    nexum-kit         (Other frameworks)
        │
        ▼
    User App
```

**Crate Responsibilities:**
- **lattice-query**: `QueryCache<K, S>`, `CacheStorage` trait, `MemoryStorage`, `QueryState` trait
- **lattice-core**: `ConnectorState` (framework-agnostic state), `Connector` trait, `EthQuery` trait, `EthQueryKey`, `Storage` trait, `ConnectionStatus`
- **lattice-leptos**: `LatticeState` (wraps `ConnectorState` with reactive signals), `LeptosQueryState`, `query()`, `eth_query()`, context functions (`lattice_state()`, `balance()`, `ens_name()`, etc.)
- **nexum-kit**: `NexumKitProvider` (configures `LatticeState`), UI components (`ConnectButton`, `ConnectModal`, `AccountModal`, `ChainModal`), themes, i18n

#### lattice-query (Framework-Agnostic Cache)

```rust
/// Trait for pluggable storage backends (memory, localStorage, IndexedDB)
pub trait CacheStorage<K: QueryKey>: Clone + Send + Sync + 'static {
    fn get<T: Clone + 'static>(&self, key: &K) -> Option<CacheEntry<T>>;
    fn set<T: Clone + Send + Sync + 'static>(&self, key: K, entry: CacheEntry<T>);
    fn remove(&self, key: &K);
    fn invalidate_matching<F>(&self, predicate: F) where F: Fn(&K) -> bool;
}

/// Framework-agnostic query state trait
pub trait QueryState<T>: Clone {
    type Data: Clone;   // Framework's reactive wrapper for Option<T>
    type Bool: Clone;   // Framework's reactive wrapper for bool
    type Error: Clone;  // Framework's reactive wrapper for Option<QueryError>

    fn data(&self) -> Self::Data;
    fn is_fetching(&self) -> Self::Bool;
    fn is_stale(&self) -> Self::Bool;
    fn error(&self) -> Self::Error;
    fn refetch(&self);
}

/// Generic query cache with pluggable storage
pub struct QueryCache<K: QueryKey, S: CacheStorage<K> = MemoryStorage<K>> {
    storage: S,
    in_flight: Arc<RwLock<HashMap<K, InFlightState>>>,
    default_options: QueryOptions,
}
```

#### lattice-core (Framework-Agnostic State & Types)

```rust
/// Framework-agnostic connection state (WASM-assumed, no Send/Sync)
/// This is the single source of truth for all connection state.
pub struct ConnectorState {
    // Internal state (not public - accessed via methods)
    status: Cell<ConnectionStatus>,
    address: Cell<Option<Address>>,
    chain: Cell<Option<Chain>>,
    provider: RefCell<Option<DynProvider>>,
    error: RefCell<Option<LatticeError>>,
    connector: RefCell<Option<Arc<dyn Connector>>>,

    // Configuration
    rpc_url_resolver: RefCell<Option<Box<dyn Fn(Chain) -> Option<String>>>>,
    storage: RefCell<Option<Arc<dyn Storage>>>,

    // Change notification
    subscribers: RefCell<Vec<Box<dyn Fn()>>>,
}

impl ConnectorState {
    /// Connect to an account via a connector
    pub async fn connect(self: Arc<Self>, connector: Arc<dyn Connector>) -> Result<(), LatticeError>;

    /// Attempt silent reconnection (for auto-reconnect)
    pub async fn reconnect(self: Arc<Self>, connector: Arc<dyn Connector>) -> Result<(), LatticeError>;

    /// Disconnect from the current account
    pub async fn disconnect(&self) -> Result<(), LatticeError>;

    /// Subscribe to state changes (for framework-specific reactive wrappers)
    pub fn subscribe(&self, callback: Box<dyn Fn()>);

    /// Configure RPC URL resolver
    pub fn set_rpc_url_resolver<F>(&self, resolver: F) where F: Fn(Chain) -> Option<String>;

    /// Configure storage for persistence
    pub fn set_storage(&self, storage: Arc<dyn Storage>);
}

/// Connector trait for wallet/account connections
#[async_trait(?Send)]
pub trait Connector: ConnectorMetadata + ConnectorLifecycle + ConnectorEvents {}

/// Ethereum-specific query keys for cache identification
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum EthQueryKey {
    Balance { chain_id: u64, address: Address },
    EnsName { address: Address },
    EnsAvatar { address: Address },
    EnsAddress { name: String },
    BlockNumber { chain_id: u64 },
    GasPrice { chain_id: u64 },
    TransactionCount { chain_id: u64, address: Address },
    Transaction { chain_id: u64, hash: B256 },
    TransactionReceipt { chain_id: u64, hash: B256 },
    ReadContract { chain_id: u64, address: Address, calldata: Bytes },
    Custom(String),
}

/// Framework-agnostic query trait
#[async_trait]
pub trait EthQuery: Clone + Send + Sync + 'static {
    type Output: Clone + Send + Sync + 'static;
    type Args: Clone + Send + Sync + 'static;

    fn key(&self, args: &Self::Args, chain_id: u64) -> EthQueryKey;
    async fn fetch<P: Provider>(&self, args: Self::Args, provider: P) -> Result<Self::Output, QueryError>;
    fn options(&self) -> QueryOptions;
}

// Implemented queries:
// - BalanceQuery, BlockNumberQuery, GasPriceQuery, TransactionCountQuery
// - EnsNameQuery, EnsAddressQuery, EnsAvatarQuery
// - ReadContractQuery<T>, ReadContractRawQuery
// - TransactionQuery, TransactionReceiptQuery

/// Extension trait for Ethereum-specific cache invalidation
pub trait EthQueryCacheExt {
    fn invalidate_chain(&self, chain_id: u64);
    fn invalidate_address(&self, address: Address);
}

pub type EthQueryCache = QueryCache<EthQueryKey>;
```

#### lattice-leptos (Leptos Bindings)

```rust
/// Leptos-specific wallet state with reactive signals.
/// Wraps ConnectorState from lattice-core and syncs via subscribe().
#[derive(Clone)]
pub struct LatticeState {
    /// The underlying framework-agnostic connector state
    inner: Arc<ConnectorState>,

    /// Reactive signals that mirror the ConnectorState (auto-synced)
    pub status: RwSignal<ConnectionStatus>,
    pub address: RwSignal<Option<Address>>,
    pub chain: RwSignal<Option<Chain>>,
    pub provider: RwSignal<Option<DynProvider>>,
    pub error: RwSignal<Option<LatticeError>>,
}

impl LatticeState {
    pub fn new() -> Self {
        let inner = Arc::new(ConnectorState::new());

        // Create signals with initial values
        let status = RwSignal::new(inner.status());
        // ... other signals

        // Subscribe to ConnectorState changes and sync signals
        inner.subscribe(Box::new(move || {
            status.set(inner.status());
            // ... sync other signals
        }));

        Self { inner, status, address, chain, provider, error }
    }

    // Delegate to ConnectorState
    pub async fn connect(&self, connector: Arc<dyn Connector>) -> Result<(), LatticeError>;
    pub async fn reconnect(&self, connector: Arc<dyn Connector>) -> Result<(), LatticeError>;
    pub async fn disconnect(&self) -> Result<(), LatticeError>;

    // Configuration
    pub fn set_rpc_url_resolver<F>(&self, resolver: F);
    pub fn set_storage(&self, storage: Arc<dyn Storage>);

    // Convenience methods (reactive)
    pub fn is_connected(&self) -> bool { self.status.get() == ConnectionStatus::Connected }
}

/// Get LatticeState from context
pub fn lattice_state() -> LatticeState { expect_context::<LatticeState>() }

/// Leptos implementation of QueryState with reactive signals
#[derive(Clone, Copy)]
pub struct LeptosQueryState<T: Clone + Send + Sync + 'static> {
    data_signal: RwSignal<Option<T>>,
    is_fetching_signal: RwSignal<bool>,
    is_stale_signal: RwSignal<bool>,
    error_signal: RwSignal<Option<QueryError>>,
    refetch_callback: StoredValue<Callback<()>>,
}

// Context functions in lattice_leptos::context:
// Account state:
pub fn account() -> LatticeState;
pub fn address() -> Signal<Option<Address>>;
pub fn chain() -> Signal<Option<Chain>>;
pub fn chain_id() -> Signal<Option<u64>>;
pub fn is_connected() -> Signal<bool>;
pub fn is_connecting() -> Signal<bool>;
pub fn is_reconnecting() -> Signal<bool>;
pub fn connection_status() -> Signal<ConnectionStatus>;

// Connected queries (require wallet):
pub fn balance(address: Signal<Option<Address>>) -> LeptosQueryState<U256>;
pub fn block_number() -> LeptosQueryState<u64>;
pub fn gas_price() -> LeptosQueryState<u128>;
pub fn transaction_count(address: Signal<Option<Address>>) -> LeptosQueryState<u64>;

// Global queries (mainnet, no wallet needed):
pub fn ens_name(address: Signal<Option<Address>>) -> LeptosQueryState<String>;
pub fn ens_address(name: Signal<Option<String>>) -> LeptosQueryState<Address>;
pub fn ens_avatar(address: Signal<Option<Address>>) -> LeptosQueryState<String>;
```

#### nexum-kit (UI Components Only)

nexum-kit now re-exports context functions from lattice-leptos (no duplicate state):

```rust
// nexum-kit/src/context.rs
// Re-export all context functions from lattice-leptos
pub use lattice_leptos::context::{
    account, address, chain, chain_id,
    is_connected, is_connecting, is_reconnecting, connection_status,
    balance, block_number, gas_price, transaction_count,
    ens_name, ens_address, ens_avatar,
};
```

This separation allows:
- **lattice-core**: Framework-agnostic state management (can be used with Dioxus, Yew, etc.)
- **lattice-leptos**: Leptos-specific reactive wrapper and context functions
- **nexum-kit**: Pure UI components, themes, and i18n (no state duplication)

### Auto-Reconnect Flow

```rust
impl NexumKitProvider {
    fn setup_auto_reconnect(&self) {
        // On mount, check localStorage for last connection
        if self.config.auto_reconnect {
            if let Some(last) = self.storage.get_last_connector() {
                // Try to reconnect silently
                spawn_local(async move {
                    self.state.status.set(ConnectionStatus::Reconnecting);

                    if let Some(connector) = self.find_connector(&last.id) {
                        match connector.reconnect().await {
                            Ok(address) => {
                                self.state.address.set(Some(address));
                                self.state.connector.set(Some(connector));
                                self.state.status.set(ConnectionStatus::Connected);
                            }
                            Err(_) => {
                                // Silent fail - user can manually connect
                                self.state.status.set(ConnectionStatus::Disconnected);
                            }
                        }
                    }
                });
            }
        }
    }
}
```

---

## Key Design Decisions

### Decision 1: Single Provider vs Multiple Providers

**Choice: Single Provider**

**Rationale:**
- Leptos signals don't require nested providers for sharing state
- Reduces boilerplate for users
- All state is accessed via context functions
- Internal organization can still be modular

**Implementation:**
```rust
#[component]
pub fn NexumKitProvider(
    config: NexumKitConfig,
    #[prop(optional)] theme: Option<Theme>,
    #[prop(optional)] theme_options: Option<ThemeOptions>,
    #[prop(optional)] locale: Option<Locale>,
    children: Children,
) -> impl IntoView {
    // Provide all contexts
    provide_context(config);
    provide_context(AccountState::new());
    provide_context(ModalState::new());
    provide_context(QueryCache::new());
    provide_context(TransactionStore::new());
    provide_context(ThemeState::new(theme, theme_options));
    provide_context(I18n::new(locale));

    // Setup auto-reconnect
    setup_auto_reconnect();

    // Setup EIP-1193 listeners
    setup_account_listeners();

    // Inject theme CSS
    inject_theme_css();

    view! {
        <div data-nk="">
            {children()}
        </div>
    }
}
```

### Decision 2: Config Builder Pattern

**Choice: Builder with sensible defaults**

**Rationale:**
- Many options have good defaults
- Users should be able to start simple and add complexity
- Type-safe configuration

**Implementation:**
```rust
// Simple setup
let config = NexumKitConfig::builder()
    .app_name("My App")
    .chains(vec![mainnet(), sepolia()])
    .build();

// Advanced setup
let config = NexumKitConfig::builder()
    .app_name("My App")
    .app_url("https://myapp.com")
    .chains(vec![
        ChainConfig::new(1)
            .rpc_url("https://my-custom-rpc.com")
            .build(),
        sepolia(),
    ])
    .connectors(vec![
        ConnectorGroup::popular(vec![
            MetaMaskConnector::new(),
            WalletConnectConnector::new(project_id),
            CoinbaseConnector::new(),
        ]),
        ConnectorGroup::other(vec![
            RainbowConnector::new(),
            TrustConnector::new(),
        ]),
    ])
    .auto_reconnect(true)
    .build();
```

### Decision 3: Chain Configuration

**Choice: Pre-defined chains with override capability**

**Rationale:**
- Most users use standard chains
- Power users need custom configuration
- Icon URLs and metadata should be built-in

**Implementation:**
```rust
// Pre-defined chains (in utils/chains.rs)
pub fn mainnet() -> ChainConfig {
    ChainConfig {
        id: 1,
        name: "Ethereum",
        rpc_url: "https://eth.llamarpc.com".into(),
        native_currency: Currency::eth(),
        block_explorer: Some("https://etherscan.io".into()),
        icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_ethereum.jpg".into()),
        testnet: false,
    }
}

pub fn sepolia() -> ChainConfig { /* ... */ }
pub fn polygon() -> ChainConfig { /* ... */ }
pub fn arbitrum() -> ChainConfig { /* ... */ }
// ... etc

// Custom chain
let custom = ChainConfig::new(12345)
    .name("My Chain")
    .rpc_url("https://rpc.mychain.com")
    .build();
```

### Decision 4: Account Connector Trait Design

**Choice: Core trait + Extension traits**

**Rationale:**
- Core trait has minimal required methods
- Extension trait provides chain operations with default implementations
- Separate events trait for optional subscription support
- Easy to implement new connectors
- Users can implement custom connectors

**Account Types:**
| Type | Examples | Provider |
|------|----------|----------|
| **Hardware** | Trezor, Ledger, Keycard | Via bridge/USB |
| **Software** | Keystores, brain wallets | Local signing |
| **Browser Extension** | MetaMask, Rainbow | Injected EIP-1193 |
| **Mobile Bridge** | WalletConnect | Relay protocol |

### Decision 5: Error Handling

**Choice: Typed errors with user-friendly messages**

**Rationale:**
- Different error types need different handling
- UI needs human-readable messages
- Debug info for developers

**Implementation:**
```rust
#[derive(Debug, Clone, thiserror::Error)]
pub enum AccountError {
    #[error("User rejected the request")]
    UserRejected,

    #[error("Account source not installed")]
    NotInstalled { connector_name: String },

    #[error("Chain not supported")]
    ChainNotSupported { chain_id: u64 },

    #[error("Already processing a request")]
    PendingRequest,

    #[error("Connection timeout")]
    Timeout,

    #[error("Not connected to any account")]
    NotConnected,

    #[error("Provider error: {message}")]
    ProviderError { message: String, code: Option<i32> },

    #[error("Unknown error: {0}")]
    Unknown(String),
}

impl AccountError {
    /// User-friendly message for UI display
    pub fn user_message(&self) -> &str {
        match self {
            Self::UserRejected => "Connection cancelled",
            Self::NotInstalled { connector_name } =>
                &format!("{} is not installed", connector_name),
            Self::NotConnected => "No account connected",
            // ...
        }
    }
}
```

### Decision 6: Storage Strategy

**Choice: Pluggable storage with localStorage default**

**Rationale:**
- localStorage works for most cases
- Some apps need custom storage (secure enclaves, etc.)
- Testability

**Implementation:**
```rust
pub trait Storage: Send + Sync {
    fn get(&self, key: &str) -> Option<String>;
    fn set(&self, key: &str, value: &str);
    fn remove(&self, key: &str);
}

pub struct LocalStorage {
    prefix: String,
}

impl Storage for LocalStorage {
    fn get(&self, key: &str) -> Option<String> {
        web_sys::window()?
            .local_storage().ok()??
            .get_item(&format!("{}.{}", self.prefix, key)).ok()?
    }
    // ...
}

// In config
let config = NexumKitConfig::builder()
    .storage(Box::new(LocalStorage::new("nk")))  // default
    // or
    .storage(Box::new(MyCustomStorage::new()))
    .build();
```

### Decision 7: Idiomatic Rust Naming (No "Hooks")

**Choice: Context functions without `use_` prefix**

**Rationale:**
- "Hook" is React terminology with specific semantics (rules of hooks)
- Leptos context functions don't have those restrictions
- Rust convention: functions that get data are named for what they return
- Cleaner, more idiomatic API

**Naming Convention:**
```rust
// ❌ React-style (avoid)
use_account()
use_balance()
use_chain_id()
use_connect_modal()

// ✅ Idiomatic Rust
account()
balance(address)
chain_id()
connect_modal()
```

---

## Implementation Plan

### Progress Summary

| Phase | Description | Status | Completed |
|-------|-------------|--------|-----------|
| Phase 1 | Core Refactoring | ✅ Complete | 11/11 |
| Phase 2 | Connector Improvements | ✅ Complete | 9/9 |
| Phase 3 | Context Function Refinement | ✅ Complete | 10/10 |
| Phase 4 | UI Integration | ✅ Complete | 8/8 |
| Phase 5 | Documentation & Examples | 🟡 In Progress | 3/5 |
| Lattice | Framework-agnostic library stack | ✅ Complete | New |

**Overall: 41/43 tasks complete (~95%)**

**Lattice Library Stack (Complete):**
- `lattice-query`: Framework-agnostic cache with `CacheStorage` trait
- `lattice-core`: `ConnectorState` + `Connector` trait + `EthQuery` + `Storage` trait
- `lattice-leptos`: `LatticeState` (wraps ConnectorState) + context functions

### Recent Commits (refactor/account-state-architecture branch)

Key changes implemented:
- `refactor(state): use AccountConnector for generic connector support` - AccountState now uses generic `AccountConnector` trait
- `feat(account): add ConnectorEvents trait for generic event handling` - Extracted event handling to dyn-compatible trait
- `refactor(account): extract InjectedProvider trait from Eip1193Connector` - Cleaner separation of concerns
- `refactor(account): rename ConnectorId to ConnectorInfo` - Better naming for connector metadata
- `refactor(account): change chain_id to chain returning Chain type` - Uses alloy `Chain` type instead of raw u64

**Auto-reconnect feature (2025-12-20):**
- `AccountState.connect/reconnect/disconnect` now accept optional `Storage` to persist connector ID
- `NexumKitProvider` attempts silent reconnection on mount if `auto_reconnect` is enabled
- Connector ID stored in `localStorage` key `nk.lastConnector`
- Example updated to include `MetaMaskConnector` in config for auto-reconnect support

**QueryCache & Context API (2025-12-20):**
- Full QueryCache implementation with stale-while-revalidate, request deduplication
- Provider layers: `CacheLayer` + `DeduplicationProviderLayer` integrated in AccountState
- Idiomatic Rust context functions: `balance()`, `ens_name()`, `ens_avatar()`, `ens_address()`
- Old `hooks/` module removed - replaced with `context/` module
- Cache invalidation on chain/account changes in NexumKitProvider
- ConnectButton uses `balance()` context function

**Lattice Library Extraction (2025-12-21):**
- Extracted `lattice-query` as framework-agnostic query cache with trait-based storage
- Created `lattice-core` with `LatticeAdapter` trait and `EthQueryKey` Ethereum-specific types
- Created `lattice-leptos` with `LeptosQueryState` implementing `QueryState` trait
- Added generic reactive wrappers to `lattice_leptos::context` (balance, ens_name, etc.)
- nexum-kit now uses lattice types: `LeptosQueryState`, `EthQueryKey`, `QueryCache`
- `CacheStorage` trait enables pluggable backends (memory, localStorage, IndexedDB)

**Lattice Query Implementations (2025-12-21):**
- Added `EthQuery` trait in `lattice-core` for framework-agnostic query definitions
- Implemented all core queries: `BalanceQuery`, `BlockNumberQuery`, `GasPriceQuery`, `TransactionCountQuery`
- Implemented ENS queries: `EnsNameQuery`, `EnsAddressQuery`, `EnsAvatarQuery`
- Implemented contract queries: `ReadContractQuery<T>` (typed via `sol!`), `ReadContractRawQuery`
- Implemented transaction queries: `TransactionQuery`, `TransactionReceiptQuery`
- Added `eth_query()` and `eth_query_global()` in `lattice-leptos` for ergonomic query creation
- Full context function set in `lattice_leptos::context`: account, address, chain, balance, ens_*, etc.
- nexum-kit updated to use lattice-leptos context functions directly

**State Consolidation (2025-12-21):**
- Created `ConnectorState` in `lattice-core` - framework-agnostic connection state with `subscribe()` for change notifications
- Updated `LatticeState` in `lattice-leptos` to wrap `ConnectorState` with reactive signals
- Signals auto-sync via `ConnectorState::subscribe()` callback
- Removed duplicate `AccountState` from `nexum-kit` - now uses `lattice_state()` directly
- Updated all nexum-kit components to use extracted signals (pattern: `let status = state.status;`)
- `NexumKitProvider` creates and configures `LatticeState`, provides to context
- Updated example app to use `lattice_state()` and `ConnectionStatus` from lattice crates
- Key pattern for closures: Extract `RwSignal` fields (which are `Copy`) before `view!` macro

---

### Phase 1: Core Refactoring (Priority: High) ✅ COMPLETE

1. **Create NexumKitConfig struct**
   - [x] Builder pattern (`NexumKitConfigBuilder`)
   - [x] Pre-defined chain helpers (`config::chains::*`)
   - [x] Validation

2. **Refactor to AccountState**
   - [x] Rename from WalletState → `AccountState`
   - [x] Add error signal (`error: RwSignal<Option<AccountError>>`)
   - [x] Add reconnecting status (`ConnectionStatus::Reconnecting`)
   - [x] Centralize provider creation (in `finalize_connection`)

3. **Implement QueryCache**
   - [x] Balance caching (via `balance()` context function)
   - [x] ENS caching (via `ens_name()`, `ens_avatar()`, `ens_address()`)
   - [x] Stale-while-revalidate pattern (in `query/mod.rs`)

4. **Add auto-reconnect**
   - [x] Store last connector ID in localStorage
   - [x] Silent reconnection on mount

### Phase 2: Connector Improvements (Priority: High) ✅ COMPLETE

1. **Create AccountConnector trait**
   - [x] Core trait with minimal methods (`AccountConnector` = `ConnectorMetadata + ConnectionLifecycle + ConnectorEvents`)
   - [x] Extension traits for chain operations (`Eip3326SwitchChain`, `Eip3085AddChain`, `SwitchOrAddChain`)
   - [x] Events trait for subscriptions (`ConnectorEvents`)

2. **Implement for MetaMask/Injected**
   - [x] EIP-1193 integration (`Eip1193Connector` trait, `InjectedProvider` trait)
   - [x] MetaMask connector (`MetaMaskConnector`)
   - [x] EIP-6963 multi-provider discovery (`setup_eip6963_discovery`)

3. **Improve error handling**
   - [x] Create `AccountError` enum
   - [x] Map JS errors to Rust errors
   - [x] Add user-friendly messages (`user_message()`)

### Phase 3: Context Function Refinement (Priority: Medium) ✅ COMPLETE

1. **Refactor account()**
   - [x] `account_state()` context function
   - [x] Returns `AccountState` with all signals and actions (design decision: direct access preferred over wrapper)

2. **Implement balance()**
   - [x] Uses QueryCache with stale-while-revalidate
   - [x] Reacts to chain changes (cache invalidation in provider)
   - [x] Returns `QueryState<U256>` with loading/error states

3. **Add new context functions** (idiomatic Rust naming, no `use_` prefix)
   - [x] `chain()` - returns `Signal<Option<Chain>>`
   - [x] `address()` - accessible via `account_state().address`
   - [x] `balance(address)` - returns `QueryState<U256>`
   - [x] `ens_name(address)` - returns `QueryState<String>`
   - [x] `ens_avatar(address)` - returns `QueryState<String>`
   - [x] `ens_address(name)` - returns `QueryState<Address>`

### Phase 4: UI Integration (Priority: Medium) ✅ COMPLETE

1. **Update ConnectModal**
   - [x] Use connector groups from config (`expect_context::<NexumKitConfig>()`)
   - [x] Show installed status (EIP-6963 discovery with "Installed" section)
   - [x] Handle errors gracefully

2. **Update ConnectButton**
   - [x] RainbowKit prop compatibility (`AccountStatus`, `ChainStatus`, `ShowBalance`)
   - [x] Uses `balance()` context function with `QueryState`
   - [x] Loading states
   - [x] Proper chain/balance display

3. **ChainModal**
   - [x] Dynamic chain list from config
   - [x] Chain switching via EIP-3326 (matches RainbowKit behavior)
   - Note: EIP-3085 add chain is available programmatically but no UI (matches RainbowKit)

### Phase 5: Documentation & Examples (Priority: Low) 🟡 IN PROGRESS

1. **Update example app**
   - [x] Show recommended setup (uses `NexumKitConfig`)
   - [x] ConnectButton permutations showcase
   - [x] ENS demo with context functions

2. **Add documentation**
   - [ ] API docs (rustdoc)
   - [x] Architecture guide (this document)
   - [ ] Migration guide from v1

---

## Migration Path

### From Current API

```rust
// BEFORE (current)
let mut transports = HashMap::new();
transports.insert(1, "https://eth.llamarpc.com".to_string());

view! {
    <NexumKitProvider transports=transports theme=LightTheme>
        <App />
    </NexumKitProvider>
}

// AFTER (new)
let config = NexumKitConfig::builder()
    .app_name("My App")
    .chains(vec![mainnet()])
    .build();

view! {
    <NexumKitProvider config=config theme=LightTheme>
        <App />
    </NexumKitProvider>
}
```

### Deprecation Strategy

1. Keep old `transports` prop working initially (deprecated warning)
2. Provide migration guide
3. Remove deprecated API in next major version

---

## RainbowKit Props Compatibility

NexumKit maintains prop compatibility with RainbowKit where possible, using Rust idioms.

### ConnectButton Props

| RainbowKit Prop | NexumKit Prop | Type | Notes |
|-----------------|---------------|------|-------|
| `accountStatus` | `account_status` | `AccountStatus` | Enum: `Avatar`, `Address`, `Full` (default) |
| `chainStatus` | `chain_status` | `ChainStatus` | Enum: `Icon`, `Name`, `Full`, `None` |
| `showBalance` | `show_balance` | `ShowBalance` | Enum: `Always`, `Never`, `Responsive` |
| `label` | `label` | `Option<String>` | Custom button label |

```rust
// RainbowKit (React)
<ConnectButton
  accountStatus="avatar"
  chainStatus="icon"
  showBalance={false}
/>

// NexumKit (Leptos) - maintains same prop names, uses Rust enums
<ConnectButton
    account_status=AccountStatus::Avatar
    chain_status=ChainStatus::Icon
    show_balance=ShowBalance::Never
/>
```

### ConnectButton.Custom

```rust
// RainbowKit (React)
<ConnectButton.Custom>
  {({ account, chain, openConnectModal }) => (
    <button onClick={openConnectModal}>Connect</button>
  )}
</ConnectButton.Custom>

// NexumKit (Leptos) - uses render prop pattern
<ConnectButtonCustom render=move |ctx| {
    view! {
        <button on:click=move |_| ctx.open_connect_modal()>
            "Connect"
        </button>
    }
}/>

// Or with the context functions directly
let modal = connect_modal();
view! {
    <button on:click=move |_| modal.open()>
        "Connect"
    </button>
}
```

### Modal Hooks → Context Functions

| RainbowKit | NexumKit | Returns |
|------------|----------|---------|
| `useConnectModal()` | `connect_modal()` | `ModalControls { open, close, is_open }` |
| `useAccountModal()` | `account_modal()` | `ModalControls { open, close, is_open }` |
| `useChainModal()` | `chain_modal()` | `ModalControls { open, close, is_open }` |

### Account/Chain Data

| RainbowKit | NexumKit | Returns |
|------------|----------|---------|
| `useAccount()` | `account()` | `AccountContext` (full context with actions) |
| `useAccount().address` | `address()` | `Signal<Option<Address>>` |
| `useChainId()` | `chain_id()` | `Signal<Option<u64>>` |
| `useBalance()` | `balance(address)` | `BalanceResult` |

---

## Comparison: RainbowKit vs NexumKit

| Aspect | RainbowKit (React) | NexumKit (Leptos) |
|--------|-------------------|-------------------|
| **Provider nesting** | 3 levels (Wagmi, Query, RK) | 1 level |
| **State management** | React Context + TanStack Query | Leptos Signals + QueryCache |
| **Reactivity** | Component re-renders | Fine-grained signal updates |
| **Config** | `getDefaultConfig()` | `NexumKitConfig::builder()` |
| **Chains** | wagmi chain definitions | Built-in `ChainConfig` |
| **Connectors** | wagmi connectors (Wallet) | `AccountConnector` trait |
| **Data functions** | Hooks (`useX()`) | Context functions (`x()`) |
| **Caching** | TanStack Query | Custom QueryCache |
| **Persistence** | wagmi storage | Pluggable Storage trait |
| **Bundle size** | ~200KB (gzip) | Target: <100KB (WASM) |

---

## Open Questions

1. **Should we support SSR?**
   - Current: CSR only
   - Consideration: SSR adds complexity, may not be needed for account UIs

2. **Should chains be dynamic or static?**
   - Current: Defined at compile time
   - Consideration: Some apps need runtime chain addition

3. **How to handle WalletConnect project ID?**
   - Current: Passed to connector
   - Consideration: Could be part of config

4. **Should we support multiple simultaneous connections?**
   - Current: Single connection
   - Consideration: Some advanced UIs show multiple accounts

---

## Conclusion

This architecture provides a clean, Leptos-native approach to account state management that:

1. **Simplifies setup** - Single provider, builder pattern config
2. **Centralizes state** - One source of truth for all account data
3. **Optimizes performance** - Fine-grained reactivity, smart caching
4. **Maintains flexibility** - Extensible traits, pluggable storage
5. **Improves DX** - Type-safe config, clear error handling
6. **Uses idiomatic Rust** - No "hooks", extension traits for optional features
7. **Preserves RainbowKit compatibility** - Same props where possible, Rust idioms where not

The implementation follows Rust idioms while maintaining API familiarity for developers coming from RainbowKit/wagmi.
