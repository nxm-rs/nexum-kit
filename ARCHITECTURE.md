# NexumKit Architecture

**Version:** 1.0
**Date:** 2025-12-22
**Status:** Core Implementation Complete

---

## Overview

NexumKit is a Leptos-based account connection library for Ethereum and EVM-compatible chains. It provides a complete UI toolkit with wallet connection, chain switching, ENS resolution, and reactive blockchain queries.

### Design Principles

1. **Single Source of Truth** - All connection state flows from `ConnectorState` in lattice-core
2. **Leptos-Native** - Uses signals and context, not React patterns
3. **Framework-Agnostic Core** - `lattice-core` has no Leptos dependency, enabling future framework ports
4. **Idiomatic Rust** - No "hooks" or "use_" prefixes; uses context functions (`balance()`, not `use_balance()`)
5. **Type Safety** - Leverages Rust's type system throughout

### Terminology

| React/RainbowKit | NexumKit (Rust) | Rationale |
|------------------|-----------------|-----------|
| Wallet | Account | An account signs transactions - hardware or software |
| Hook (`useX`) | Context function (`x()`) | Leptos idiom |
| `useAccount()` | `lattice_state()` | Direct access to reactive state |
| `useBalance()` | `balance(addr)` | Returns `LeptosQueryState<U256>` |
| `RainbowKitAuthenticationProvider` | `AuthenticationProvider` | SIWE auth wrapper |
| `createAuthenticationAdapter` | `AuthenticationAdapter` trait | Backend integration |

---

## Crate Structure

```
crates/
├── lattice-query/        # Framework-agnostic query cache
├── lattice-core/         # Connection state, connectors, queries, storage
├── lattice-leptos/       # Leptos reactive wrapper, context functions
├── nexum-kit/            # UI components, themes, i18n
├── alloy-eip1193/        # EIP-1193 browser wallet provider
├── nexum-button/         # Standalone connect button
└── create-leptos-nexumkit/  # CLI scaffolding (placeholder)
```

### Dependency Graph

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
    nexum-kit         (Future frameworks)
        │
        ▼
    User App
```

---

## Core Crates

### lattice-query

Framework-agnostic query cache with stale-while-revalidate semantics.

**Key Types:**
- `QueryCache<K, S>` - Generic cache with pluggable storage
- `CacheStorage` trait - Backend abstraction (memory, localStorage, IndexedDB)
- `MemoryStorage` - Default in-memory cache
- `QueryState` trait - Framework-agnostic query state
- `QueryOptions` - Stale time, cache time, retry config

### lattice-core

Framework-agnostic connection state and Ethereum query definitions.

**Connection State:**
```rust
pub struct ConnectorState {
    status: Cell<ConnectionStatus>,
    address: Cell<Option<Address>>,
    chain: Cell<Option<Chain>>,
    provider: RefCell<Option<DynProvider>>,
    error: RefCell<Option<LatticeError>>,
    connector: RefCell<Option<Arc<dyn Connector>>>,
    subscribers: RefCell<Vec<Box<dyn Fn()>>>,  // Change notifications
}
```

**Connector Traits:**
- `ConnectorMetadata` - ID, name, icon, download URLs
- `ConnectorLifecycle` - connect(), reconnect(), disconnect()
- `ConnectorEvents` - on_accounts_changed, on_chain_changed, etc.
- `Connector` - Blanket trait combining all three

**Query System:**
- `EthQueryKey` - Cache keys for balance, ENS, transactions, etc.
- `EthQuery` trait - Defines how to fetch and cache data
- Implementations: `BalanceQuery`, `BlockNumberQuery`, `GasPriceQuery`, `TransactionCountQuery`, `EnsNameQuery`, `EnsAddressQuery`, `EnsAvatarQuery`, `ReadContractQuery<T>`, `TransactionQuery`, etc.

**EIP Support:**
- `Eip3326SwitchChain` - Chain switching
- `Eip3085AddChain` - Adding new chains
- `SwitchOrAddChain` - Combined operation

### lattice-leptos

Leptos-specific reactive wrapper and context functions.

**LatticeState:**
```rust
pub struct LatticeState {
    inner: Arc<ConnectorState>,       // Underlying state
    pub status: RwSignal<ConnectionStatus>,
    pub address: RwSignal<Option<Address>>,
    pub chain: RwSignal<Option<Chain>>,
    pub provider: RwSignal<Option<DynProvider>>,
    pub error: RwSignal<Option<LatticeError>>,
}
```

Signals auto-sync via `ConnectorState::subscribe()` callback mechanism.

**Context Functions:**

Account state:
- `lattice_state()` - Full reactive state
- `address()` - `Signal<Option<Address>>`
- `chain()` - `Signal<Option<Chain>>`
- `is_connected()`, `is_connecting()`, `is_reconnecting()`

Queries (with builder pattern):
- `balance(address)` → `BalanceBuilder` → `.at_block()` → `.build()` → `LeptosQueryState<U256>`
- `block_number()` → `LeptosQueryState<u64>`
- `gas_price()` → `LeptosQueryState<u128>`
- `transaction_count(address)` → `TransactionCountBuilder`
- `ens_name(address)`, `ens_address(name)`, `ens_avatar(address)`
- `read_contract<T>(args)` for typed contract calls

**LeptosQueryState:**
```rust
pub struct LeptosQueryState<T> {
    data: RwSignal<Option<T>>,
    is_fetching: RwSignal<bool>,
    is_stale: RwSignal<bool>,
    error: RwSignal<Option<QueryError>>,
}

pub trait QueryStateExt {
    fn is_loading(&self) -> bool;  // fetching && no data
}
```

### alloy-eip1193

EIP-1193 provider implementation for browser wallets.

**Key Types:**
- `Eip1193Transport` - Alloy transport over `window.ethereum`
- `Eip1193Signer` - Signs messages and typed data
- `Eip1193Layer` - Alloy provider layer routing transactions through wallet
- `Eip1193Error` - Structured error with code and user message

### nexum-kit

UI components and application-level configuration.

**Components:**
- `NexumKitProvider` - Configures LatticeState, themes, i18n
- `ConnectButton` - Main entry point (with `AccountStatus`, `ChainStatus`, `ShowBalance` props)
- `ConnectModal` - Wallet selection (EIP-6963 discovery, connector groups)
- `AccountModal` - Connected account display, disconnect
- `ChainModal` - Network switching

**Configuration:**
```rust
let config = NexumKitConfig::builder()
    .app_name("My App")
    .chain(chains::mainnet())
    .chain(chains::sepolia())
    .connector_group(ConnectorGroup::popular(vec![
        Arc::new(MetaMaskConnector::new()),
    ]))
    .build();
```

**Themes:**
- `LightTheme`, `DarkTheme`, `MidnightTheme`
- `ThemeOptions` - accent color, border radius, font stack, overlay blur
- CSS variables injected at runtime

**i18n:**
- Locales: `en_us`, `es_es`, `fr_fr`
- Accessed via `use_i18n().t("key")`

---

## State Flow

```
User Action (click connect)
         │
         ▼
NexumKitProvider (provides LatticeState to context)
         │
         ▼
ConnectModal (lists connectors from config)
         │
         ▼
connector.connect() → Address
         │
         ▼
ConnectorState.connect(connector)
  ├── Sets status, address, chain, provider
  ├── Sets up EIP-1193 event listeners
  ├── Persists connector ID to Storage
  └── Notifies subscribers
         │
         ▼
LatticeState (via subscribe callback)
  └── Updates RwSignals (status, address, chain, etc.)
         │
         ▼
UI Components react (ConnectButton shows address, balance queries run)
```

---

## Query Flow

```
balance(address).build()
         │
         ▼
eth_query(BalanceQuery, args_signal)
         │
         ├─► Check cache (sync, immediate)
         │   └─► If fresh, return cached data
         │
         ├─► If stale/missing, start fetch (Effect)
         │   ├─► Check FetchSubscribers for deduplication
         │   └─► If already fetching, subscribe to completion
         │
         ▼
Fetch completes
  ├─► Update cache
  ├─► Notify all subscribers
  └─► Update LeptosQueryState signals
         │
         ▼
UI reactively updates
```

---

## Auto-Reconnect Flow

```
Page Load
    │
    ▼
NexumKitProvider::mount
    │
    ├─► Check localStorage for "nk.lastConnector"
    │
    ▼
If found, find connector by ID
    │
    ▼
lattice_state.reconnect(connector)
    ├─► Sets status = Reconnecting
    ├─► Calls connector.reconnect() (silent, no UI)
    └─► On success: status = Connected, address set
```

---

## SIWE Authentication (Planned)

Sign-In with Ethereum (EIP-4361) enables authenticated sessions using wallet signatures.
NexumKit leverages the `alloy-siwe` crate from the local alloy fork for message handling.

### alloy-siwe Integration

The `alloy-siwe` crate provides:

```rust
// From alloy-siwe (already implemented)
pub struct Message {
    pub scheme: Option<String>,
    pub domain: Authority,
    pub address: Address,
    pub statement: Option<String>,
    pub uri: UriString,
    pub version: Version,
    pub chain_id: u64,
    pub nonce: String,
    pub issued_at: TimeStamp,
    pub expiration_time: Option<TimeStamp>,
    pub not_before: Option<TimeStamp>,
    pub request_id: Option<String>,
    pub resources: Vec<UriString>,
}

// Typestate builder - compile-time required field validation
let message = Message::builder()
    .domain("example.com".parse().unwrap())
    .address(addr)
    .uri("https://example.com".parse().unwrap())
    .chain_id(1)
    .nonce(nonce)
    .issued_at(OffsetDateTime::now_utc().into())
    .statement("Sign in to Example")  // optional
    .build();

// Verification
message.verify_eip191(&signature)?;        // EOA verification
message.verify(&signature, &opts)?;        // With time/domain/nonce validation
provider.verify_siwe(&message, &sig, &opts).await?;  // + EIP-1271 contract wallets
```

### Authentication Status

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthenticationStatus {
    Loading,         // Initial check in progress
    Unauthenticated, // Not signed in
    Authenticated,   // Signed in with valid session
}
```

### Authentication Adapter Trait

```rust
/// Framework-agnostic authentication adapter (lattice-core)
/// Uses alloy_siwe::Message as the concrete message type
#[async_trait(?Send)]
pub trait AuthenticationAdapter: Send + Sync {
    /// Fetch a nonce from the authentication backend
    async fn get_nonce(&self) -> Result<String, AuthError>;

    /// Create an authentication message
    fn create_message(&self, args: CreateMessageArgs) -> alloy_siwe::Message;

    /// Verify the signed message with the backend
    async fn verify(&self, message: alloy_siwe::Message, signature: Bytes) -> Result<bool, AuthError>;

    /// Sign out of the authentication session
    async fn sign_out(&self) -> Result<(), AuthError>;
}

#[derive(Debug, Clone)]
pub struct CreateMessageArgs {
    pub nonce: String,
    pub address: Address,
    pub chain_id: u64,
}
```

### SIWE Authentication Flow

```
User clicks "Connect"
        │
        ▼
ConnectModal opens → User selects wallet
        │
        ▼
Wallet connects → address + chain obtained
        │
        ▼
Check AuthenticationStatus
        │
        ├─► If 'authenticated' → Done, close modal
        │
        └─► If 'unauthenticated' → Start SIWE flow
                    │
                    ├──► adapter.get_nonce() → fetch from backend
                    │
                    ├──► adapter.create_message() → uses alloy_siwe::MessageBuilder
                    │
                    ├──► message.to_string() → EIP-4361 formatted message
                    │
                    ├──► User signs message in wallet (personal_sign)
                    │
                    └──► adapter.verify(message, signature) → backend validates
                                │
                                ▼
                    Backend creates session, status → 'authenticated'
```

### Leptos Integration

```rust
/// Authentication provider component (lattice-leptos)
#[component]
pub fn AuthenticationProvider<A: AuthenticationAdapter + 'static>(
    adapter: A,
    #[prop(into)] status: Signal<AuthenticationStatus>,
    #[prop(default = true)] enabled: bool,
    children: Children,
) -> impl IntoView {
    // Provides auth context
    // Auto sign-out on wallet disconnect
    // Auto sign-out on account change
}

/// Context functions
pub fn auth_status() -> Signal<AuthenticationStatus>;
pub fn is_authenticated() -> Signal<bool>;
```

### Backend Integration

```rust
/// Trait for SIWE backend operations
#[async_trait(?Send)]
pub trait SiweBackend: Send + Sync {
    async fn get_nonce(&self) -> Result<String, AuthError>;
    async fn verify(&self, message: &str, signature: &str) -> Result<bool, AuthError>;
    async fn sign_out(&self) -> Result<(), AuthError>;
}

/// HTTP-based backend (calls your REST API)
pub struct HttpSiweBackend {
    nonce_url: String,
    verify_url: String,
    sign_out_url: String,
}

/// SIWE adapter using alloy-siwe for message creation
pub struct SiweAdapter<B: SiweBackend> {
    domain: http::uri::Authority,
    uri: iri_string::types::UriString,
    statement: Option<String>,
    backend: B,
}

impl<B: SiweBackend> AuthenticationAdapter for SiweAdapter<B> {
    fn create_message(&self, args: CreateMessageArgs) -> alloy_siwe::Message {
        alloy_siwe::Message::builder()
            .domain(self.domain.clone())
            .address(args.address)
            .uri(self.uri.clone())
            .chain_id(args.chain_id)
            .nonce(args.nonce)
            .issued_at(time::OffsetDateTime::now_utc().into())
            .statement(self.statement.clone().unwrap_or_default())
            .build()
    }
    // ... other methods delegate to backend
}
```

### Usage Example (Planned)

```rust
use nexum_kit::prelude::*;
use nexum_kit::auth::{AuthenticationProvider, HttpSiweBackend, SiweAdapter};

fn main() {
    let config = NexumKitConfig::builder()
        .app_name("My dApp")
        .chain(chains::mainnet())
        .build();

    // Create SIWE adapter with HTTP backend
    let backend = HttpSiweBackend::new()
        .nonce_url("/api/siwe/nonce")
        .verify_url("/api/siwe/verify")
        .sign_out_url("/api/siwe/logout");

    let siwe_adapter = SiweAdapter::new(
        "mydapp.com".parse().unwrap(),           // domain
        "https://mydapp.com".parse().unwrap(),   // uri
        Some("Sign in to My dApp".to_string()),  // statement
        backend,
    );

    // Track auth status (you own this signal)
    let (auth_status, set_auth_status) = signal(AuthenticationStatus::Loading);

    mount_to_body(move || view! {
        <NexumKitProvider config=config theme=LightTheme>
            <AuthenticationProvider
                adapter=siwe_adapter
                status=auth_status
            >
                <App />
            </AuthenticationProvider>
        </NexumKitProvider>
    });
}
```

### Server-Side Verification (Axum Example)

```rust
use alloy_siwe::{Message, VerificationOpts};
use alloy_primitives::Signature;

async fn verify_siwe(
    message_str: &str,
    signature_hex: &str,
    expected_nonce: &str,
) -> Result<Address, VerificationError> {
    let message: Message = message_str.parse()?;
    let signature = Signature::from_hex(signature_hex)?;

    let opts = VerificationOpts {
        nonce: Some(expected_nonce.to_string()),
        domain: Some("mydapp.com".parse().unwrap()),
        timestamp: Some(time::OffsetDateTime::now_utc()),
    };

    // For EOA wallets
    message.verify(&signature, &opts)?;

    // For contract wallets (EIP-1271), use provider.verify_siwe()
    Ok(message.address)
}
```

### Key Design Decisions

1. **Uses alloy-siwe** - No external SIWE dependency; integrated with alloy primitives
2. **Status is external** - Your app owns the auth status signal; NexumKit reacts to it
3. **Adapter is pluggable** - Implement `AuthenticationAdapter` for any backend (REST, GraphQL, etc.)
4. **SIWE is optional** - Only wrap with `AuthenticationProvider` if you need authentication
5. **Auto sign-out** - Wallet disconnect or account change triggers `sign_out()` automatically
6. **EIP-1271 ready** - Server can use `SiweExt::verify_siwe()` for contract wallet support

---

## Implemented Features

### Core
- [x] Framework-agnostic `ConnectorState` with subscribe mechanism
- [x] Leptos reactive wrapper `LatticeState`
- [x] Auto-sync of signals via callbacks
- [x] EIP-1193 transport and signer
- [x] Query caching with stale-while-revalidate
- [x] Query deduplication via FetchSubscribers

### Connectors
- [x] `MetaMaskConnector` (injected provider)
- [x] EIP-6963 wallet discovery
- [x] EIP-3326 chain switching
- [x] EIP-3085 add chain (programmatic)
- [x] Event handling (accounts changed, chain changed, disconnect)

### Queries
- [x] Balance, block number, gas price, transaction count
- [x] ENS name, address, avatar, resolver, text records
- [x] Transaction, transaction receipt, confirmations
- [x] Storage at, bytecode, proof (EIP-1186)
- [x] Typed contract calls (`ReadContractQuery<T>`)
- [x] Global queries (mainnet ENS without wallet)

### UI
- [x] `ConnectButton` with responsive props
- [x] `ConnectModal` with EIP-6963 discovery
- [x] `AccountModal` with ENS display
- [x] `ChainModal` for network switching
- [x] Light, Dark, Midnight themes
- [x] Theme switching at runtime
- [x] i18n (en_us, es_es, fr_fr)

### Persistence
- [x] Auto-reconnect on page reload
- [x] Connector ID in localStorage
- [x] Query cache (in-memory)

---

## Not Yet Implemented

### Authentication (uses alloy-siwe from local alloy fork)
- [ ] `AuthenticationAdapter` trait in lattice-core
- [ ] `AuthenticationStatus` enum in lattice-core
- [ ] `AuthenticationProvider` component in lattice-leptos
- [ ] `auth_status()`, `is_authenticated()` context functions
- [ ] `SiweBackend` trait and `HttpSiweBackend` implementation
- [ ] `SiweAdapter` using `alloy_siwe::MessageBuilder`
- [ ] ConnectModal SIWE flow integration
- [ ] Server-side verification examples (Axum)

### Connectors
- [ ] WalletConnect v2
- [ ] Coinbase Wallet
- [ ] Rainbow Wallet
- [ ] Trust Wallet
- [ ] Hardware wallets (Ledger, Trezor)
- [ ] Other injected wallets (73+ in RainbowKit)

### Features
- [ ] Transaction store (persistent pending tx tracking)
- [ ] Cool mode (confetti)
- [ ] Mobile deep linking
- [ ] QR code scanning

### Tooling
- [ ] CLI scaffolding (`create-leptos-nexumkit`)
- [ ] API documentation (rustdoc)
- [ ] Unit tests
- [ ] Integration tests

### Documentation
- [ ] Migration guide from v1
- [ ] Documentation site

---

## Usage Example

```rust
use nexum_kit::prelude::*;
use nexum_kit::config::chains;

fn main() {
    let config = NexumKitConfig::builder()
        .app_name("My dApp")
        .chain(chains::mainnet())
        .chain(chains::sepolia())
        .connector_group(ConnectorGroup::popular(vec![
            Arc::new(MetaMaskConnector::new()),
        ]))
        .build();

    mount_to_body(|| view! {
        <NexumKitProvider config=config theme=LightTheme>
            <App />
        </NexumKitProvider>
    });
}

#[component]
fn App() -> impl IntoView {
    let state = lattice_state();
    let addr = state.address;
    let my_balance = balance(Signal::derive(move || addr.get())).build();

    view! {
        <ConnectButton />
        <ConnectModal />
        <AccountModal />
        <ChainModal />

        <Show when=move || state.status.get() == ConnectionStatus::Connected>
            <p>"Balance: " {move || my_balance.data().get().map(|b| format!("{}", b))}</p>
        </Show>
    }
}
```

---

## File Structure Reference

```
crates/nexum-kit/src/
├── lib.rs              # Re-exports
├── prelude.rs          # Common imports
├── context.rs          # Re-exports from lattice-leptos
├── config/
│   ├── mod.rs
│   ├── builder.rs      # NexumKitConfigBuilder
│   └── chain.rs        # ChainConfig, pre-defined chains
├── components/
│   ├── mod.rs
│   ├── provider.rs     # NexumKitProvider
│   ├── connect_button.rs
│   ├── modals/
│   │   ├── connect.rs
│   │   ├── account.rs
│   │   └── chain.rs
│   └── primitives/
│       ├── dialog.rs
│       ├── box_component.rs
│       └── qr_code.rs
├── theme/
│   ├── mod.rs
│   ├── types.rs        # Theme trait, options
│   ├── provider.rs     # ThemeProvider, CSS injection
│   ├── light.rs
│   ├── dark.rs
│   └── midnight.rs
├── state/
│   ├── mod.rs
│   ├── modal.rs        # ModalState, ModalType
│   └── transaction.rs  # TransactionStore (partial)
├── i18n/
│   ├── mod.rs
│   └── locales/
│       ├── en_us.rs
│       ├── es_es.rs
│       └── fr_fr.rs
└── utils/
    ├── mod.rs
    ├── format.rs       # Address formatting, emoji avatars
    └── chains.rs       # Chain helper functions
```

---

## Version History

| Version | Date | Changes |
|---------|------|---------|
| 1.2 | 2025-12-23 | Updated SIWE to use alloy-siwe from local alloy fork |
| 1.1 | 2025-12-22 | Added SIWE authentication architecture (planned) |
| 1.0 | 2025-12-22 | Initial architecture document |

---

*This document supersedes ARCHITECTURE_PLAN.md and consolidates the current implementation state.*
