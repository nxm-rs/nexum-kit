# NexumKit Architecture Plan: State Management & Provider Design

**Version:** 1.0
**Date:** 2025-12-19
**Status:** Design Phase

---

## Table of Contents

1. [Executive Summary](#executive-summary)
2. [Current State Analysis](#current-state-analysis)
3. [RainbowKit Provider Architecture](#rainbowkit-provider-architecture)
4. [Proposed NexumKit Architecture](#proposed-nexumkit-architecture)
5. [Key Design Decisions](#key-design-decisions)
6. [Implementation Plan](#implementation-plan)
7. [Migration Path](#migration-path)

---

## Executive Summary

This document outlines the state management and provider architecture for NexumKit, a Leptos-based wallet connection library. The goal is to create a clean, ergonomic API that provides a single source of truth for wallet state while being idiomatic to Rust/Leptos.

### Key Principles

1. **Single Source of Truth** - All wallet state flows from one central location
2. **Leptos-Native** - Use signals and context, not React patterns forced into Rust
3. **Minimal Boilerplate** - Simple setup without excessive provider nesting
4. **Type Safety** - Leverage Rust's type system for compile-time guarantees
5. **Flexibility** - Support various use cases (single chain, multi-chain, custom transports)

---

## Current State Analysis

### What We Have Now

```
NexumKitProvider
├── ModalState (RwSignal<ModalType>)
├── ConnectionState
│   ├── status: RwSignal<ConnectionStatus>
│   ├── address: RwSignal<Option<Address>>
│   ├── chain_id: RwSignal<Option<u64>>
│   ├── connector_id: RwSignal<Option<String>>
│   ├── provider: RwSignal<Option<WalletProvider>>
│   └── transports: HashMap<u64, String>  // RPC URLs
├── TransactionStore (localStorage-backed)
└── i18n (Locale context)
```

### Current Strengths

1. **Clean signal-based reactivity** - Fine-grained updates
2. **Context-based state sharing** - Components access state via hooks
3. **EIP-1193 event sync** - Auto-updates on wallet events
4. **Transaction persistence** - localStorage integration
5. **Theme CSS injection** - Dynamic theming

### Current Weaknesses

1. **No wallet persistence** - Must reconnect on page reload
2. **Hard-coded chain info** - Adding chains requires code changes
3. **Balance hook creates redundant provider** - Doesn't use ConnectionState's provider
4. **No error boundaries** - Errors not gracefully handled
5. **Memory leaks** - Event listener closures are leaked
6. **No auto-reconnect** - Must manually reconnect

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

    /// Wallet connectors to support
    pub wallets: Vec<WalletGroup>,

    /// App metadata for WalletConnect
    pub app_info: AppInfo,

    /// Initial chain ID (defaults to first in chains)
    pub initial_chain_id: Option<u64>,

    /// Auto-reconnect to last wallet on page load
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

/// App metadata for wallet connections
pub struct AppInfo {
    pub name: String,
    pub description: Option<String>,
    pub url: Option<String>,
    pub icon: Option<String>,
}

/// Grouped wallets for display (like RainbowKit)
pub struct WalletGroup {
    pub name: String,
    pub wallets: Vec<Box<dyn WalletConnector>>,
}
```

### State Architecture

```
NexumKitProvider
│
├── NexumKitConfig (provided as context)
│   └── Static configuration (chains, wallets, app info)
│
├── WalletState (central state - all signals)
│   ├── status: RwSignal<ConnectionStatus>
│   ├── address: RwSignal<Option<Address>>
│   ├── chain_id: RwSignal<Option<u64>>
│   ├── connector: RwSignal<Option<Arc<dyn WalletConnector>>>
│   ├── provider: RwSignal<Option<Arc<WalletProvider>>>
│   └── error: RwSignal<Option<WalletError>>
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

### Hook Architecture

```rust
// Primary hook - returns everything
pub fn use_wallet() -> WalletContext {
    WalletContext {
        // Connection state
        address: Signal<Option<Address>>,
        chain_id: Signal<Option<u64>>,
        is_connected: Signal<bool>,
        is_connecting: Signal<bool>,
        is_reconnecting: Signal<bool>,

        // Actions
        connect: Callback<WalletConnector>,
        disconnect: Callback<()>,
        switch_chain: Callback<u64>,

        // Provider access
        provider: Signal<Option<Arc<WalletProvider>>>,

        // Error state
        error: Signal<Option<WalletError>>,
    }
}

// Specialized hooks (use the same underlying state)
pub fn use_balance(address: Option<Address>) -> BalanceResult;
pub fn use_ens_name(address: Option<Address>) -> Option<String>;
pub fn use_ens_avatar(address: Option<Address>) -> Option<String>;
pub fn use_chain_id() -> Option<u64>;
pub fn use_account() -> Option<Address>;

// Modal hooks
pub fn use_connect_modal() -> ModalControls;
pub fn use_account_modal() -> ModalControls;
pub fn use_chain_modal() -> ModalControls;
```

### Query Cache Design

Instead of TanStack Query, we implement a lightweight cache:

```rust
pub struct QueryCache {
    inner: RwSignal<CacheInner>,
}

struct CacheInner {
    balances: HashMap<(Address, u64), CachedEntry<U256>>,
    ens_names: HashMap<Address, CachedEntry<Option<String>>>,
    // ... other caches
}

struct CachedEntry<T> {
    value: T,
    fetched_at: Instant,
    stale_time: Duration,
    is_fetching: bool,
}

impl QueryCache {
    /// Get cached value or fetch if stale/missing
    pub async fn get_balance(
        &self,
        address: Address,
        chain_id: u64,
        provider: &WalletProvider,
    ) -> Result<U256, Error> {
        // Check cache
        if let Some(entry) = self.get_cached_balance(address, chain_id) {
            if !entry.is_stale() {
                return Ok(entry.value);
            }
        }

        // Fetch and cache
        let balance = provider.get_balance(address).await?;
        self.set_balance(address, chain_id, balance);
        Ok(balance)
    }
}
```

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
- All state is accessed via hooks that pull from context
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
    provide_context(WalletState::new());
    provide_context(ModalState::new());
    provide_context(QueryCache::new());
    provide_context(TransactionStore::new());
    provide_context(ThemeState::new(theme, theme_options));
    provide_context(I18n::new(locale));

    // Setup auto-reconnect
    setup_auto_reconnect();

    // Setup EIP-1193 listeners
    setup_wallet_listeners();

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
    .wallets(vec![
        WalletGroup::popular(vec![
            MetaMaskWallet::new(),
            WalletConnectWallet::new(project_id),
            CoinbaseWallet::new(),
        ]),
        WalletGroup::other(vec![
            RainbowWallet::new(),
            TrustWallet::new(),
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

### Decision 4: Wallet Connector Abstraction

**Choice: Trait-based with built-in implementations**

**Rationale:**
- Consistent interface across wallet types
- Easy to add new wallets
- Users can implement custom connectors

**Implementation:**
```rust
#[async_trait(?Send)]
pub trait WalletConnector: Debug {
    /// Unique identifier for this connector
    fn id(&self) -> &str;

    /// Display metadata
    fn metadata(&self) -> WalletMetadata;

    /// Check if wallet is available
    fn is_installed(&self) -> bool;

    /// Get the raw provider (window.ethereum or equivalent)
    fn get_provider(&self) -> Option<JsValue>;

    /// Request connection
    async fn connect(&self) -> Result<Address, WalletError>;

    /// Attempt silent reconnection
    async fn reconnect(&self) -> Result<Address, WalletError>;

    /// Disconnect
    async fn disconnect(&self) -> Result<(), WalletError>;

    /// Get connected accounts
    async fn get_accounts(&self) -> Result<Vec<Address>, WalletError>;

    /// Get current chain ID
    async fn get_chain_id(&self) -> Result<u64, WalletError>;

    /// Request chain switch
    async fn switch_chain(&self, chain_id: u64) -> Result<(), WalletError>;

    /// Add a new chain to wallet
    async fn add_chain(&self, chain: &ChainConfig) -> Result<(), WalletError>;

    /// Subscribe to account changes
    fn on_accounts_changed(&self, callback: Box<dyn Fn(Vec<Address>)>);

    /// Subscribe to chain changes
    fn on_chain_changed(&self, callback: Box<dyn Fn(u64)>);

    /// Subscribe to disconnect
    fn on_disconnect(&self, callback: Box<dyn Fn()>);
}
```

### Decision 5: Error Handling

**Choice: Typed errors with user-friendly messages**

**Rationale:**
- Different error types need different handling
- UI needs human-readable messages
- Debug info for developers

**Implementation:**
```rust
#[derive(Debug, Clone, thiserror::Error)]
pub enum WalletError {
    #[error("User rejected the request")]
    UserRejected,

    #[error("Wallet not installed")]
    NotInstalled { wallet_name: String },

    #[error("Chain not supported by wallet")]
    ChainNotSupported { chain_id: u64 },

    #[error("Already processing a request")]
    PendingRequest,

    #[error("Connection timeout")]
    Timeout,

    #[error("Provider error: {message}")]
    ProviderError { message: String, code: Option<i32> },

    #[error("Unknown error: {0}")]
    Unknown(String),
}

impl WalletError {
    /// User-friendly message for UI display
    pub fn user_message(&self) -> &str {
        match self {
            Self::UserRejected => "Connection cancelled",
            Self::NotInstalled { wallet_name } =>
                &format!("{} is not installed", wallet_name),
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

---

## Implementation Plan

### Phase 1: Core Refactoring (Priority: High)

1. **Create NexumKitConfig struct**
   - Builder pattern
   - Pre-defined chain helpers
   - Validation

2. **Refactor WalletState**
   - Add error signal
   - Add reconnecting status
   - Centralize provider creation

3. **Implement QueryCache**
   - Balance caching
   - ENS caching
   - Stale-while-revalidate pattern

4. **Add auto-reconnect**
   - Store last connector ID
   - Silent reconnection on mount

### Phase 2: Connector Improvements (Priority: High)

1. **Standardize WalletConnector trait**
   - Add all required methods
   - Implement for MetaMask
   - Add EIP-6963 integration

2. **Improve error handling**
   - Create WalletError enum
   - Map JS errors to Rust errors
   - Add user-friendly messages

3. **Add chain switching**
   - `switch_chain()` method
   - `add_chain()` for unknown chains
   - Update state on chain change

### Phase 3: Hook Refinement (Priority: Medium)

1. **Refactor use_wallet()**
   - Return WalletContext with actions
   - Remove duplicate state derivation

2. **Fix use_balance()**
   - Use central provider
   - Add caching via QueryCache
   - React to chain changes

3. **Add new hooks**
   - `use_chain_id()`
   - `use_account()`
   - `use_switch_chain()`

### Phase 4: UI Integration (Priority: Medium)

1. **Update ConnectModal**
   - Use wallet groups
   - Show installed status
   - Handle errors gracefully

2. **Update ConnectButton**
   - Show error states
   - Loading states
   - Proper chain/balance display

3. **Add ChainModal improvements**
   - Dynamic chain list from config
   - Add chain capability

### Phase 5: Documentation & Examples (Priority: Low)

1. **Update example app**
   - Show recommended setup
   - Demonstrate all features

2. **Add documentation**
   - API docs
   - Architecture guide
   - Migration guide from v1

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
2. Provide codemod or migration guide
3. Remove deprecated API in next major version

---

## Comparison: RainbowKit vs NexumKit

| Aspect | RainbowKit (React) | NexumKit (Leptos) |
|--------|-------------------|-------------------|
| **Provider nesting** | 3 levels (Wagmi, Query, RK) | 1 level |
| **State management** | React Context + TanStack Query | Leptos Signals + QueryCache |
| **Reactivity** | Component re-renders | Fine-grained signal updates |
| **Config** | `getDefaultConfig()` | `NexumKitConfig::builder()` |
| **Chains** | wagmi chain definitions | Built-in `ChainConfig` |
| **Connectors** | wagmi connectors | `WalletConnector` trait |
| **Caching** | TanStack Query | Custom QueryCache |
| **Persistence** | wagmi storage | Pluggable Storage trait |
| **Bundle size** | ~200KB (gzip) | Target: <100KB (gzip) |

---

## Open Questions

1. **Should we support SSR?**
   - Current: CSR only
   - Consideration: SSR adds complexity, may not be needed for wallet UIs

2. **Should chains be dynamic or static?**
   - Current: Defined at compile time
   - Consideration: Some apps need runtime chain addition

3. **How to handle WalletConnect project ID?**
   - Current: Passed to connector
   - Consideration: Could be part of config

4. **Should we support multiple simultaneous connections?**
   - Current: Single connection
   - Consideration: Some advanced UIs show multiple wallets

---

## Conclusion

This architecture provides a clean, Leptos-native approach to wallet state management that:

1. **Simplifies setup** - Single provider, builder pattern config
2. **Centralizes state** - One source of truth for all wallet data
3. **Optimizes performance** - Fine-grained reactivity, smart caching
4. **Maintains flexibility** - Extensible traits, pluggable storage
5. **Improves DX** - Type-safe config, clear error handling

The implementation follows Rust idioms while maintaining API familiarity for developers coming from RainbowKit/wagmi.
