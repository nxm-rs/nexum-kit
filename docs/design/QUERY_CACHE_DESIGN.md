# Query Cache Architecture Design

**Status:** In Progress (Phase 5 Complete)
**Date:** 2025-12-20
**Updated:** 2025-12-20

## Overview

This document describes the caching architecture for nexum-kit, implementing the `QueryCache` component defined in the main [ARCHITECTURE_PLAN.md](../../ARCHITECTURE_PLAN.md).

The design combines:

1. **Application-level QueryCache** - Central cache for derived data with stale-while-revalidate
2. **Provider-level RpcCacheLayer** - Transparent RPC response caching via alloy layers

## Alignment with Architecture Principles

From ARCHITECTURE_PLAN.md:

| Principle | Application in QueryCache |
|-----------|---------------------------|
| **Single Source of Truth** | QueryCache provided as context, all queries flow through it |
| **Leptos-Native** | Uses signals and context, not React patterns |
| **Minimal Boilerplate** | Simple `balance(address)` API, automatic caching |
| **Type Safety** | Strongly typed `QueryKey` enum, generic cache entries |
| **Idiomatic Rust** | Context functions like `balance()`, not `use_balance()` |
| **Flexibility** | Pluggable via context, configurable stale/cache times |

## Goals

- **Reduce RPC calls** - Cache responses, deduplicate parallel requests
- **Improve UX** - Stale-while-revalidate, instant cache hits
- **Developer ergonomics** - Simple context function API, automatic cache management
- **WASM compatibility** - No file I/O, single-threaded safe

## Non-Goals

- Server-side rendering support (CSR only for now)
- Cross-tab cache synchronization
- Offline-first / persistence (deferred to v2)

---

## Architecture

This follows the state architecture from ARCHITECTURE_PLAN.md:

```
NexumKitProvider
│
├── NexumKitConfig (provided as context)
│   └── Static configuration (chains, connectors, app info)
│
├── AccountState (central state - all signals)
│   ├── status: RwSignal<ConnectionStatus>
│   ├── address: RwSignal<Option<Address>>
│   ├── chain: RwSignal<Option<Chain>>
│   ├── connector: RwSignal<Option<Arc<dyn AccountConnector>>>
│   ├── provider: RwSignal<Option<Arc<Provider>>>  ← Used by QueryCache
│   └── error: RwSignal<Option<AccountError>>
│
├── QueryCache (replaces TanStack Query)  ← THIS DOCUMENT
│   ├── balances: HashMap<(Address, ChainId), CachedEntry<U256>>
│   ├── ens_names: HashMap<Address, CachedEntry<Option<String>>>
│   ├── ens_avatars: HashMap<Address, CachedEntry<Option<String>>>
│   ├── block_numbers: HashMap<ChainId, CachedEntry<u64>>
│   └── in_flight: HashMap<QueryKey, InFlightRequest>
│
├── ModalState (UI state)
├── TransactionStore (persistent)
└── ThemeState
```

### Provider Layer Architecture

```
AccountState.provider
│
├── RpcCacheLayer (block-aware response cache)
│   └── LRU<RequestHash, JsonResponse>
│
├── DeduplicationLayer (coalesce parallel requests)
│   └── InFlight<RequestHash, Vec<Receiver>>
│
├── WalletLayer (tx routing)
│   └── Routes wallet ops to EIP-1193, reads to RPC
│
└── HttpTransport / Eip1193Transport
```

---

## Part 1: QueryCache (Application Layer)

### 1.1 Core Types

✅ **IMPLEMENTED** - See `crates/nexum-kit/src/query/`:
- `key.rs` - `QueryKey` enum
- `state.rs` - `CacheEntry<T>`, `QueryState<T>`, `QueryOptions`
- `error.rs` - `QueryError`

### 1.2 QueryCache Implementation

✅ **IMPLEMENTED** - See `crates/nexum-kit/src/query/cache.rs`

Key implementation notes:
- Uses `Arc<RwLock<>>` instead of `Rc<RefCell<>>` for thread-safety (Leptos context requires `Send + Sync`)
- Uses `web_time::Instant` for WASM-compatible timestamps
- In-flight tracking provides `is_fetching()` check - callers skip fetching if already in-flight
- Full waiter channel deduplication (subscribers receiving result) deferred - simple polling approach for now

### 1.3 Query Context Function

✅ **IMPLEMENTED** - See `crates/nexum-kit/src/query/mod.rs`

Key implementation notes:
- Uses `StoredValue` for options/cache to avoid move issues in closures
- Closures require `Send + Sync` bounds for Leptos `Callback`
- Effect handles initial fetch and re-fetch on key changes
- Deduplication via `is_fetching()` check before starting new fetch
- Stale-while-revalidate: returns cached data immediately, refetches in background if stale

### 1.4 Context Functions (Idiomatic Rust API)

These are the user-facing context functions. Following ARCHITECTURE_PLAN.md naming conventions:

| React/RainbowKit | NexumKit | Notes |
|------------------|----------|-------|
| `useBalance()` | `balance()` | No prefix, returns `QueryState<U256>` |
| `useEnsName()` | `ens_name()` | No prefix, returns `QueryState<String>` |
| `useEnsAvatar()` | `ens_avatar()` | No prefix, returns `QueryState<String>` |

```rust
/// Get balance for an address (uses cache)
///
/// # Example
/// ```rust
/// let bal = balance(address);
///
/// view! {
///     <Show when=move || bal.is_fetching.get()>
///         "Loading..."
///     </Show>
///     {move || bal.data.get().map(|b| format!("{} ETH", format_ether(b)))}
/// }
/// ```
pub fn balance(
    address: impl Into<MaybeSignal<Option<Address>>>,
) -> QueryState<U256> {
    let address = address.into();
    let state = account_state();

    query(
        move || {
            let addr = address.get()?;
            let chain = state.chain.get()?;
            Some(QueryKey::Balance {
                chain_id: chain.id(),
                address: addr
            })
        },
        move |key| {
            let provider = state.provider.get();
            async move {
                let QueryKey::Balance { address, .. } = key else {
                    return Err(QueryError::InvalidKey);
                };
                let provider = provider.ok_or(QueryError::NotConnected)?;
                provider.get_balance(address)
                    .await
                    .map_err(|e| QueryError::Rpc(e.to_string()))
            }
        },
        QueryOptions {
            stale_time: Duration::from_secs(15),
            cache_time: Duration::from_secs(60),
            refetch_on_focus: true,
            ..Default::default()
        },
    )
}

/// Get ENS name for an address (uses cache)
///
/// ENS resolution always happens on mainnet regardless of current chain.
///
/// # Example
/// ```rust
/// let name = ens_name(address);
///
/// view! {
///     {move || name.data.get().unwrap_or_else(|| format_address(address.get()))}
/// }
/// ```
pub fn ens_name(
    address: impl Into<MaybeSignal<Option<Address>>>,
) -> QueryState<String> {
    let address = address.into();

    query(
        move || {
            let addr = address.get()?;
            Some(QueryKey::EnsName { address: addr })
        },
        move |key| async move {
            let QueryKey::EnsName { address } = key else {
                return Err(QueryError::InvalidKey);
            };

            // ENS is always on mainnet
            let provider = create_mainnet_provider();
            provider.lookup_address(&address)
                .await
                .map_err(|e| QueryError::Rpc(e.to_string()))
        },
        QueryOptions {
            stale_time: Duration::from_secs(300),  // ENS names rarely change
            cache_time: Duration::from_secs(3600), // Cache for 1 hour
            refetch_on_focus: false,
            ..Default::default()
        },
    )
}

/// Get ENS avatar URL for an address (uses cache)
///
/// # Example
/// ```rust
/// let avatar = ens_avatar(address);
///
/// view! {
///     {move || avatar.data.get().map(|url| view! {
///         <img src=url alt="Avatar" />
///     })}
/// }
/// ```
pub fn ens_avatar(
    address: impl Into<MaybeSignal<Option<Address>>>,
) -> QueryState<String> {
    let address = address.into();

    query(
        move || {
            let addr = address.get()?;
            Some(QueryKey::EnsAvatar { address: addr })
        },
        move |key| async move {
            let QueryKey::EnsAvatar { address } = key else {
                return Err(QueryError::InvalidKey);
            };

            let provider = create_mainnet_provider();
            // First get ENS name, then resolve avatar
            let name = provider.lookup_address(&address).await?;
            provider.resolve_avatar(&name)
                .await
                .map_err(|e| QueryError::Rpc(e.to_string()))
        },
        QueryOptions {
            stale_time: Duration::from_secs(600),
            cache_time: Duration::from_secs(3600),
            refetch_on_focus: false,
            ..Default::default()
        },
    )
}
```

---

## Part 2: RpcCacheLayer (Provider Layer)

### 2.1 WASM-Compatible Cache Layer (ProviderLayer)

✅ **IMPLEMENTED** - See `crates/nexum-kit/src/provider/cache.rs`

Key implementation notes:
- Uses alloy's `ProviderLayer<P, N>` trait pattern for WASM compatibility
- Custom LRU cache implementation (no external dependency, WASM-safe)
- Uses `Arc<RwLock<>>` for thread-safety with `web_time::Instant` for timestamps
- Caches immutable methods at Provider level:
  - `get_transaction_by_hash`
  - `get_transaction_receipt`
  - `get_logs` (only when filter has specific block hash)
- Delegates state-changing methods (balance, nonce, code) to inner provider
- Uses `keccak256` for params hashing
- Shared cache persists across chain switches via `AccountState`

### 2.2 Request Deduplication Layer (ProviderLayer)

✅ **IMPLEMENTED** - See `crates/nexum-kit/src/provider/dedup.rs`

Key implementation notes:
- Uses alloy's `ProviderLayer<P, N>` trait pattern with fan-out support
- When multiple components request the same data simultaneously:
  1. First request (primary) makes the actual RPC call
  2. Subsequent requests (secondary) wait on a shared result
  3. When RPC completes, all waiters receive the response
  4. Entry is cleaned up when all waiters have received the result
- Uses `CachedResult` wrapper for fan-out (since `TransportError` doesn't implement Clone)
- `yield_now()` for WASM-compatible async yielding in polling loop
- Thread-safe with `Arc<RwLock<>>`

### 2.3 Integration with AccountState

✅ **IMPLEMENTED** - Layers are now integrated into `AccountState`:

```rust
// In AccountState - layers are stored as StoredValue for persistence
pub struct AccountState {
    // ... existing signals ...
    cache_layer: StoredValue<CacheLayer>,
    dedup_layer: StoredValue<DeduplicationProviderLayer>,
}

// In finalize_connection - provider built with layers
let cache_layer = self.cache_layer.get_value();
let dedup_layer = self.dedup_layer.get_value();
let provider = ProviderBuilder::new()
    .layer(dedup_layer)
    .layer(cache_layer)
    .layer(wallet_layer)
    .connect_http(url);
```

The layers are also applied when the provider is rebuilt on chain change.

---

## Part 3: Integration

### 3.1 Provider Setup

✅ **IMPLEMENTED** - Layers are integrated with AccountState. See `crates/nexum-kit/src/state/account.rs`:

```rust
// AccountState creates providers with caching and deduplication layers
let cache_layer = self.cache_layer.get_value();
let dedup_layer = self.dedup_layer.get_value();
let provider = ProviderBuilder::new()
    .layer(dedup_layer)       // Deduplicate parallel requests (fan-out)
    .layer(cache_layer)       // Cache immutable RPC responses
    .layer(wallet_layer)      // Route wallet ops to EIP-1193
    .connect_http(url);

let provider: AccountProvider = Arc::new(provider);
```

The same layer configuration is applied:
- In `finalize_connection` (initial connection)
- In `finalize_connection_dyn` (dynamic connector version)
- In `on_chain_changed` handlers (when chain switches)

### 3.2 Context Setup

Following the single-provider pattern from ARCHITECTURE_PLAN.md:

```rust
#[component]
pub fn NexumKitProvider<T: Theme + Clone + 'static>(
    config: NexumKitConfig,
    #[prop(optional)] theme: Option<T>,
    #[prop(optional)] theme_options: Option<ThemeOptions>,
    #[prop(optional)] locale: Option<Locale>,
    children: Children,
) -> impl IntoView where T: Default {
    // Provide all contexts (per ARCHITECTURE_PLAN.md)
    provide_context(config.clone());
    provide_context(AccountState::new());
    provide_context(ModalState::new());
    provide_context(TransactionStore::new());
    provide_context(ThemeState::new(theme, theme_options));
    provide_context(I18n::new(locale));

    // NEW: Provide QueryCache
    let query_cache = QueryCache::new();
    provide_context(query_cache.clone());

    // NEW: Create RPC cache layer (shared across chain switches)
    let rpc_cache = RpcCacheLayer::new(1000);
    provide_context(rpc_cache);

    // NEW: Create deduplication layer
    let dedup_layer = DeduplicationLayer::new();
    provide_context(dedup_layer);

    // Setup auto-reconnect (existing)
    setup_auto_reconnect();

    // Setup EIP-1193 listeners (existing)
    setup_account_listeners();

    // NEW: Invalidate cache on chain change
    Effect::new({
        let query_cache = query_cache.clone();
        let state = account_state();

        move |prev_chain: Option<Option<Chain>>| {
            let current_chain = state.chain.get();

            if let (Some(Some(prev)), Some(current)) = (prev_chain, current_chain) {
                if prev.id() != current.id() {
                    // Chain changed, invalidate chain-specific queries
                    query_cache.invalidate_chain(prev.id());
                    log::debug!("Invalidated cache for chain {}", prev.id());
                }
            }

            current_chain
        }
    });

    // Inject theme CSS (existing)
    inject_theme_css();

    view! {
        <div data-nk="">
            {children()}
        </div>
    }
}
```

### 3.3 Migration from Current Hooks

Following the naming convention from ARCHITECTURE_PLAN.md:

```rust
// BEFORE: Current hooks (React-style naming)
pub fn use_balance(address: Signal<Option<Address>>) -> BalanceInfo {
    // Creates new provider per call, no caching, no dedup
}

pub fn use_ens_name(address: Signal<Option<Address>>) -> Signal<Option<String>> {
    // Basic in-flight check, no proper caching
}

// AFTER: Context functions (idiomatic Rust naming)
pub fn balance(address: impl Into<MaybeSignal<Option<Address>>>) -> QueryState<U256> {
    // Uses QueryCache, proper SWR, request deduplication
}

pub fn ens_name(address: impl Into<MaybeSignal<Option<Address>>>) -> QueryState<String> {
    // Uses QueryCache, long cache time (ENS rarely changes)
}
```

### 3.4 Breaking Change: Remove `use_*` Functions

The old React-style `use_*` functions will be removed entirely (not deprecated). This is a breaking change but aligns with the idiomatic Rust naming convention from ARCHITECTURE_PLAN.md.

**Removed:**
- `use_balance()` → use `balance()`
- `use_ens_name()` → use `ens_name()`
- `use_ens_avatar()` → use `ens_avatar()`
- `use_ens_address()` → use `ens_address()`

**Migration:**
```rust
// BEFORE
let bal = use_balance(address);
let name = use_ens_name(address);

// AFTER
let bal = balance(address);
let name = ens_name(address);
```

The return type also changes from custom types (e.g., `BalanceInfo`) to the unified `QueryState<T>`.

---

## Part 4: Cache Invalidation Strategy

### 4.1 Automatic Invalidation

| Event | Invalidation |
|-------|--------------|
| Chain switch | All chain-specific queries (balance, block number) |
| Account change | All address-specific queries for old address |
| New block | Optional: stale all balance queries |
| Window focus | Refetch stale queries |

### 4.2 Manual Invalidation

```rust
// Invalidate specific query
query_client.invalidate(&QueryKey::Balance {
    chain_id: 1,
    address: my_addr
});

// Invalidate by pattern
query_client.invalidate_matching(|key| matches!(key, QueryKey::EnsName { .. }));

// Invalidate everything
query_client.clear();
```

### 4.3 Transaction-Based Invalidation

```rust
// After sending a transaction, invalidate sender's balance
async fn send_transaction(tx: TransactionRequest) -> Result<TxHash> {
    let hash = provider.send_transaction(tx).await?;

    // Invalidate sender's balance after tx
    query_client.invalidate(&QueryKey::Balance {
        chain_id: current_chain_id,
        address: tx.from,
    });

    Ok(hash)
}
```

---

## Part 5: File Structure

Following the existing crate organization:

```
crates/nexum-kit/src/
├── query/                    # NEW: Query cache module
│   ├── mod.rs               # Re-exports, query() function
│   ├── cache.rs             # QueryCache implementation
│   ├── key.rs               # QueryKey enum
│   ├── state.rs             # QueryState, CacheEntry, QueryOptions
│   └── error.rs             # QueryError
│
├── provider/                 # Provider layers (ProviderLayer pattern)
│   ├── mod.rs
│   ├── cache.rs             # CacheLayer (WASM-compatible, ProviderLayer)
│   ├── dedup.rs             # DeduplicationProviderLayer (fan-out)
│   └── client.rs            # HTTP provider creation utilities
│
├── context/                  # Context functions (idiomatic Rust API)
│   ├── mod.rs               # Re-exports all context functions
│   ├── account.rs           # account(), address(), chain()
│   ├── balance.rs           # balance() - uses QueryCache
│   ├── ens.rs               # ens_name(), ens_avatar() - uses QueryCache
│   └── modal.rs             # connect_modal(), account_modal(), chain_modal()
│
├── state/                    # Existing state modules
│   ├── account.rs           # AccountState
│   ├── modal.rs             # ModalState
│   └── transaction.rs       # TransactionStore
│
├── config/                   # Existing config modules
│   ├── mod.rs
│   ├── builder.rs           # NexumKitConfigBuilder
│   ├── chains.rs            # Pre-defined chains
│   └── storage.rs           # Storage trait
│
└── components/               # Existing UI components
    ├── provider.rs          # NexumKitProvider (updated for QueryCache)
    └── ...

# REMOVED (breaking change):
# ├── hooks/                 # Old React-style use_* functions
```

---

## Part 6: API Summary

### QueryCache API

```rust
impl QueryCache {
    fn new() -> Self;
    fn get<T>(&self, key: &QueryKey) -> Option<CacheEntry<T>>;
    fn set<T>(&self, key: QueryKey, data: T, options: &QueryOptions);
    fn invalidate(&self, key: &QueryKey);
    fn invalidate_matching<F: Fn(&QueryKey) -> bool>(&self, f: F);
    fn invalidate_chain(&self, chain_id: u64);
    fn clear(&self);
}
```

### Low-Level Query Function

```rust
/// Low-level query primitive (most users won't need this directly)
fn query<T, K, F, Fut>(
    key_fn: K,
    fetch_fn: F,
    options: QueryOptions,
) -> QueryState<T>;

struct QueryState<T> {
    data: Signal<Option<T>>,
    is_fetching: Signal<bool>,
    is_stale: Signal<bool>,
    error: Signal<Option<QueryError>>,
    refetch: Callback<()>,
}
```

### Context Functions (Public API)

Following ARCHITECTURE_PLAN.md naming conventions (no `use_` prefix):

```rust
// Balance
fn balance(address: impl Into<MaybeSignal<Option<Address>>>) -> QueryState<U256>;

// ENS
fn ens_name(address: impl Into<MaybeSignal<Option<Address>>>) -> QueryState<String>;
fn ens_avatar(address: impl Into<MaybeSignal<Option<Address>>>) -> QueryState<String>;
fn ens_address(name: impl Into<MaybeSignal<Option<String>>>) -> QueryState<Address>;

// Block
fn block_number() -> QueryState<u64>;
```

### Comparison: React/RainbowKit vs NexumKit

| React/wagmi | NexumKit | Notes |
|-------------|----------|-------|
| `useBalance()` | `balance()` | Returns `QueryState<U256>` |
| `useEnsName()` | `ens_name()` | Returns `QueryState<String>` |
| `useEnsAvatar()` | `ens_avatar()` | Returns `QueryState<String>` |
| `useBlockNumber()` | `block_number()` | Returns `QueryState<u64>` |
| TanStack Query | QueryCache | Simpler, Leptos-native |

---

## Implementation Order

### v1 Scope (Core Caching)

1. **Phase 1: QueryCache Core** ✅ COMPLETE
   - [x] QueryKey enum
   - [x] CacheEntry, QueryState, QueryOptions types
   - [x] QueryError enum
   - [x] QueryCache basic implementation (get, set, invalidate)
   - [x] Basic in-flight request tracking (is_fetching, mark_fetching, mark_complete)
   - [x] Provide via NexumKitProvider context

2. **Phase 2: query() Context Function** ✅ COMPLETE
   - [x] Basic query function with caching
   - [x] Request deduplication via in-flight check (skip fetch if already fetching)
   - [x] Stale-while-revalidate pattern
   - [x] Manual refetch callback

3. **Phase 3: Provider Layers** ✅ COMPLETE
   - [x] CacheLayer as ProviderLayer (WASM-compatible, LRU, block-aware)
   - [x] DeduplicationProviderLayer with fan-out support
   - [x] Integration with AccountState (layers stored in StoredValue, applied to all providers)

4. **Phase 4: Context Functions (Breaking Change)** ✅ COMPLETE
   - [x] Create `context/` module with new API
   - [x] Implement `balance()` using QueryCache
   - [x] Implement `ens_name()` using QueryCache
   - [x] Implement `ens_address()` using QueryCache
   - [x] Implement `ens_avatar()` using QueryCache
   - [x] Remove old `hooks/` module (breaking change)
   - [x] Migrate `ConnectButton` to use `balance()` context function

5. **Phase 5: Cache Invalidation** ✅ COMPLETE
   - [x] Invalidate on chain switch (Effect in NexumKitProvider)
   - [x] Invalidate on account change (Effect in NexumKitProvider)
   - [ ] Invalidate after transaction sent (deferred - requires transaction hook integration)

### Component Integration

The following components now use the QueryCache via context functions:

| Component | Context Function | Benefit |
|-----------|------------------|---------|
| `ConnectButton` | `balance()` | Cached balance display, deduplication across multiple buttons |
| `EnsDemo` (example) | `ens_name()`, `ens_avatar()`, `ens_address()` | Cached ENS lookups |
| `DemoSection` (example) | `ens_name()`, `ens_avatar()` | Cached ENS for connected account |

### v2 Scope (Advanced Features - Deferred)

6. **Phase 6: Refetch Behaviors**
   - [ ] Window focus refetch
   - [ ] Configurable refetch intervals
   - [ ] Retry logic with exponential backoff

7. **Phase 7: Persistence**
   - [ ] IndexedDB integration for ENS cache
   - [ ] Cache versioning and migration
   - [ ] Max age for persisted entries

8. **Phase 8: Optimistic Updates**
   - [ ] Optimistic cache updates before tx confirms
   - [ ] Rollback on tx failure
   - [ ] Gas estimation integration

---

## Design Decisions

### 1. Separate Caches for RpcCacheLayer and QueryClient

**Decision:** Keep separate caches.

**Rationale:**
- **RpcCacheLayer** caches raw JSON-RPC responses (bytes/strings) - keyed by method + params hash
- **QueryClient** caches typed Rust values (`U256`, `String`, etc.) - keyed by semantic `QueryKey`
- Different lifetimes: RPC cache can be aggressive (immutable past block data), QueryClient needs finer-grained staleness
- Different eviction strategies: RPC cache is LRU, QueryClient is time-based with stale/expire

### 2. Optimistic Updates - Deferred to v2

**Decision:** Skip optimistic updates for v1.

**What optimistic updates would do:**
```
Without optimistic updates:
1. User sends 1 ETH → UI shows "Pending..."
2. Wait for tx confirmation (15+ seconds)
3. Refetch balance from RPC
4. UI finally updates: 10 ETH → 9 ETH

With optimistic updates:
1. User sends 1 ETH → UI immediately shows 9 ETH (optimistic)
2. Tx confirms in background
3. Refetch balance to verify
4. If mismatch, rollback to actual value
```

**Why defer:**
- Adds significant complexity (rollback logic, gas estimation edge cases)
- Simple invalidation after tx is sufficient for v1
- Can be added later without breaking changes

**v1 approach:** Invalidate sender's balance after transaction is sent, triggering a refetch.

### 3. Persistence Strategy - In-Memory for v1, IndexedDB for ENS in v2

**Decision:** In-memory only for v1. Optional IndexedDB for ENS data in v2.

**IndexedDB Pros:**
| Benefit | Description |
|---------|-------------|
| Faster initial load | ENS names/avatars from previous session load instantly |
| Reduced RPC calls | Don't re-fetch data user already saw yesterday |
| Offline resilience | Show cached data even if RPC temporarily down |

**IndexedDB Cons:**
| Drawback | Description |
|----------|-------------|
| Stale data risk | Cached balance from yesterday is wrong today |
| Complexity | Async API, schema migrations, versioning |
| Cache invalidation | When to clear? User confusion if stale |
| Privacy concerns | Addresses/balances persisted on disk |

**What makes sense to persist (v2):**
| Data | Persist? | Reason |
|------|----------|--------|
| ENS names | ✅ Yes | Rarely change, expensive to resolve |
| ENS avatars | ✅ Yes | Large payloads, rarely change |
| Balances | ❌ No | Change frequently, stale = bad UX |
| Block numbers | ❌ No | Always changing |

**v2 API sketch:**
```rust
QueryOptions {
    persist: true,  // Only for ENS queries
    persist_key: "ens_cache",
    max_persist_age: Duration::from_secs(86400 * 7), // 7 days
}
```

### 4. Cache Size Limits

**Decision:** LRU eviction with configurable max entries.

- QueryClient: Default 500 entries
- RpcCacheLayer: Default 1000 entries
- Both configurable via options
