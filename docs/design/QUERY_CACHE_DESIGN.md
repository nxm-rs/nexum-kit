# Query Cache Architecture Design

**Status:** Draft
**Date:** 2025-12-20
**Author:** Claude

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

```rust
/// Unique identifier for a cached query
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum QueryKey {
    /// Balance for an address on a specific chain
    Balance { chain_id: u64, address: Address },

    /// ENS name for an address (always mainnet)
    EnsName { address: Address },

    /// ENS avatar URL for an address
    EnsAvatar { address: Address },

    /// ENS address resolution
    EnsAddress { name: String },

    /// Block number for a chain
    BlockNumber { chain_id: u64 },

    /// Custom query with string key
    Custom(String),
}

/// Cache entry with metadata
#[derive(Clone)]
pub struct CacheEntry<T> {
    /// The cached data
    pub data: T,

    /// When this entry was fetched
    pub fetched_at: Instant,

    /// When this entry becomes stale (triggers background refetch)
    pub stale_at: Instant,

    /// When this entry expires (must refetch before use)
    pub expires_at: Option<Instant>,
}

/// Query state exposed to components
#[derive(Clone, Copy)]
pub struct QueryState<T: Clone + 'static> {
    /// The current data (may be stale)
    pub data: Signal<Option<T>>,

    /// Whether we're currently fetching
    pub is_fetching: Signal<bool>,

    /// Whether the data is stale (background refetch in progress)
    pub is_stale: Signal<bool>,

    /// Last error, if any
    pub error: Signal<Option<QueryError>>,

    /// Manually trigger a refetch
    pub refetch: Callback<()>,
}

/// Configuration for a query
#[derive(Clone)]
pub struct QueryOptions {
    /// Time until data is considered stale (default: 30s)
    pub stale_time: Duration,

    /// Time until cached data expires completely (default: 5min)
    pub cache_time: Duration,

    /// Refetch when window regains focus (default: true)
    pub refetch_on_focus: bool,

    /// Refetch interval (default: None)
    pub refetch_interval: Option<Duration>,

    /// Retry failed queries (default: 3)
    pub retry_count: u32,

    /// Retry delay (default: 1s, doubles each retry)
    pub retry_delay: Duration,
}

impl Default for QueryOptions {
    fn default() -> Self {
        Self {
            stale_time: Duration::from_secs(30),
            cache_time: Duration::from_secs(300),
            refetch_on_focus: true,
            refetch_interval: None,
            retry_count: 3,
            retry_delay: Duration::from_secs(1),
        }
    }
}
```

### 1.2 QueryCache Implementation

```rust
/// Central query cache manager
///
/// Provided via Leptos context, manages all cached queries.
/// This replaces TanStack Query in the React/RainbowKit stack.
#[derive(Clone)]
pub struct QueryCache {
    /// The cache store (type-erased for flexibility)
    cache: Rc<RefCell<HashMap<QueryKey, Box<dyn Any>>>>,

    /// Track in-flight requests for deduplication
    in_flight: Rc<RefCell<HashMap<QueryKey, InFlightRequest>>>,

    /// Default options for queries
    default_options: QueryOptions,

    /// Subscribers for cache invalidation notifications
    subscribers: Rc<RefCell<HashMap<QueryKey, Vec<Callback<()>>>>>,
}

struct InFlightRequest {
    /// Senders waiting for this request to complete
    waiters: Vec<oneshot::Sender<Result<Box<dyn Any>, QueryError>>>,
}

impl QueryCache {
    pub fn new() -> Self {
        Self {
            cache: Rc::new(RefCell::new(HashMap::new())),
            in_flight: Rc::new(RefCell::new(HashMap::new())),
            default_options: QueryOptions::default(),
            subscribers: Rc::new(RefCell::new(HashMap::new())),
        }
    }

    /// Get cached data if available and not expired
    pub fn get<T: Clone + 'static>(&self, key: &QueryKey) -> Option<CacheEntry<T>> {
        let cache = self.cache.borrow();
        cache.get(key)
            .and_then(|entry| entry.downcast_ref::<CacheEntry<T>>())
            .filter(|entry| {
                // Check if expired
                entry.expires_at.map_or(true, |exp| Instant::now() < exp)
            })
            .cloned()
    }

    /// Set cached data
    pub fn set<T: Clone + 'static>(&self, key: QueryKey, data: T, options: &QueryOptions) {
        let now = Instant::now();
        let entry = CacheEntry {
            data,
            fetched_at: now,
            stale_at: now + options.stale_time,
            expires_at: Some(now + options.cache_time),
        };

        self.cache.borrow_mut().insert(key.clone(), Box::new(entry));

        // Notify subscribers
        if let Some(subs) = self.subscribers.borrow().get(&key) {
            for callback in subs {
                callback.run(());
            }
        }
    }

    /// Invalidate a specific query
    pub fn invalidate(&self, key: &QueryKey) {
        self.cache.borrow_mut().remove(key);

        // Notify subscribers to refetch
        if let Some(subs) = self.subscribers.borrow().get(key) {
            for callback in subs {
                callback.run(());
            }
        }
    }

    /// Invalidate queries matching a predicate
    pub fn invalidate_matching<F: Fn(&QueryKey) -> bool>(&self, predicate: F) {
        let keys_to_remove: Vec<_> = self.cache.borrow()
            .keys()
            .filter(|k| predicate(k))
            .cloned()
            .collect();

        for key in keys_to_remove {
            self.invalidate(&key);
        }
    }

    /// Invalidate all queries for a specific chain (e.g., on chain switch)
    pub fn invalidate_chain(&self, chain_id: u64) {
        self.invalidate_matching(|key| match key {
            QueryKey::Balance { chain_id: cid, .. } => *cid == chain_id,
            QueryKey::BlockNumber { chain_id: cid } => *cid == chain_id,
            _ => false,
        });
    }

    /// Check if a request is already in flight
    pub fn is_fetching(&self, key: &QueryKey) -> bool {
        self.in_flight.borrow().contains_key(key)
    }

    /// Register as waiting for an in-flight request
    pub fn wait_for_inflight<T: Clone + 'static>(
        &self,
        key: &QueryKey,
    ) -> Option<oneshot::Receiver<Result<T, QueryError>>> {
        let mut in_flight = self.in_flight.borrow_mut();

        if let Some(request) = in_flight.get_mut(key) {
            let (tx, rx) = oneshot::channel();
            request.waiters.push(tx);
            Some(rx)
        } else {
            None
        }
    }

    /// Mark a request as in-flight
    pub fn mark_fetching(&self, key: QueryKey) {
        self.in_flight.borrow_mut().insert(key, InFlightRequest {
            waiters: Vec::new(),
        });
    }

    /// Complete an in-flight request, notifying all waiters
    pub fn complete_fetch<T: Clone + 'static>(
        &self,
        key: &QueryKey,
        result: Result<T, QueryError>,
    ) {
        if let Some(request) = self.in_flight.borrow_mut().remove(key) {
            for waiter in request.waiters {
                let _ = waiter.send(result.clone());
            }
        }
    }
}
```

### 1.3 Query Context Function

Following the idiomatic Rust naming convention from ARCHITECTURE_PLAN.md (no `use_` prefix):

```rust
/// Create a cached query with automatic fetching and caching
///
/// This is the low-level query primitive. Most users should use
/// the specialized context functions like `balance()`, `ens_name()`, etc.
///
/// # Example
/// ```rust
/// // Low-level query (rarely needed directly)
/// let balance = query(
///     move || QueryKey::Balance {
///         chain_id: chain_id.get(),
///         address: address.get()?
///     },
///     move |key| async move {
///         let QueryKey::Balance { address, .. } = key else { unreachable!() };
///         provider.get_balance(address).await
///     },
///     QueryOptions::default(),
/// );
///
/// view! {
///     <Show when=move || balance.is_fetching.get()>
///         "Loading..."
///     </Show>
///     {move || balance.data.get().map(|b| format!("{} ETH", b))}
/// }
/// ```
pub fn query<T, K, F, Fut>(
    key_fn: K,
    fetch_fn: F,
    options: QueryOptions,
) -> QueryState<T>
where
    T: Clone + 'static,
    K: Fn() -> Option<QueryKey> + 'static,
    F: Fn(QueryKey) -> Fut + Clone + 'static,
    Fut: Future<Output = Result<T, QueryError>> + 'static,
{
    let cache = expect_context::<QueryCache>();

    let data = RwSignal::new(None::<T>);
    let is_fetching = RwSignal::new(false);
    let is_stale = RwSignal::new(false);
    let error = RwSignal::new(None::<QueryError>);

    let refetch = Callback::new({
        let cache = cache.clone();
        let fetch_fn = fetch_fn.clone();
        let options = options.clone();

        move |_| {
            let Some(key) = key_fn() else { return };

            // Check if already fetching
            if cache.is_fetching(&key) {
                return;
            }

            let cache = cache.clone();
            let fetch_fn = fetch_fn.clone();
            let options = options.clone();
            let key_clone = key.clone();

            cache.mark_fetching(key.clone());
            is_fetching.set(true);

            spawn_local(async move {
                let result = fetch_fn(key_clone.clone()).await;

                match &result {
                    Ok(value) => {
                        cache.set(key_clone.clone(), value.clone(), &options);
                        data.set(Some(value.clone()));
                        error.set(None);
                        is_stale.set(false);
                    }
                    Err(e) => {
                        error.set(Some(e.clone()));
                    }
                }

                cache.complete_fetch(&key_clone, result);
                is_fetching.set(false);
            });
        }
    });

    // Effect to handle key changes and initial fetch
    Effect::new({
        let cache = cache.clone();
        let options = options.clone();
        let refetch = refetch.clone();

        move |_| {
            let Some(key) = key_fn() else {
                data.set(None);
                return;
            };

            // Check cache first
            if let Some(entry) = cache.get::<T>(&key) {
                data.set(Some(entry.data.clone()));

                // Check if stale
                if Instant::now() >= entry.stale_at {
                    is_stale.set(true);
                    refetch.run(());
                }
            } else {
                // Not in cache, fetch
                refetch.run(());
            }
        }
    });

    // Optional: refetch on window focus
    if options.refetch_on_focus {
        // TODO: Add window focus listener
    }

    // Optional: refetch interval
    if let Some(interval) = options.refetch_interval {
        // TODO: Add interval timer
    }

    QueryState {
        data: data.into(),
        is_fetching: is_fetching.into(),
        is_stale: is_stale.into(),
        error: error.into(),
        refetch,
    }
}
```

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

### 2.1 WASM-Compatible Cache Layer

```rust
/// WASM-compatible RPC response cache layer
///
/// Caches immutable RPC responses (past blocks only).
/// Does NOT cache queries with block tags like "latest", "pending".
pub struct RpcCacheLayer {
    cache: Rc<RefCell<LruCache<CacheKey, CachedResponse>>>,
}

#[derive(Clone, Hash, PartialEq, Eq)]
struct CacheKey {
    method: String,
    params_hash: B256,
}

#[derive(Clone)]
struct CachedResponse {
    data: String,  // JSON response
    cached_at: Instant,
}

impl RpcCacheLayer {
    pub fn new(max_entries: usize) -> Self {
        Self {
            cache: Rc::new(RefCell::new(LruCache::new(
                NonZeroUsize::new(max_entries).unwrap()
            ))),
        }
    }

    /// Check if a method should be cached
    fn is_cacheable(method: &str, params: &[u8]) -> bool {
        // Only cache these methods
        let cacheable_methods = [
            "eth_getBalance",
            "eth_getCode",
            "eth_getStorageAt",
            "eth_getTransactionByHash",
            "eth_getTransactionReceipt",
            "eth_getBlockByHash",
            "eth_call",
        ];

        if !cacheable_methods.contains(&method) {
            return false;
        }

        // Don't cache if params contain block tags
        let params_str = String::from_utf8_lossy(params);
        let has_block_tag = params_str.contains("\"latest\"")
            || params_str.contains("\"pending\"")
            || params_str.contains("\"earliest\"")
            || params_str.contains("\"safe\"")
            || params_str.contains("\"finalized\"");

        !has_block_tag
    }

    fn cache_key(method: &str, params: &[u8]) -> CacheKey {
        let mut hasher = Keccak256::new();
        hasher.update(method.as_bytes());
        hasher.update(params);

        CacheKey {
            method: method.to_string(),
            params_hash: B256::from_slice(&hasher.finalize()),
        }
    }
}

impl<S> tower::Layer<S> for RpcCacheLayer {
    type Service = RpcCacheService<S>;

    fn layer(&self, inner: S) -> Self::Service {
        RpcCacheService {
            inner,
            cache: self.cache.clone(),
        }
    }
}

pub struct RpcCacheService<S> {
    inner: S,
    cache: Rc<RefCell<LruCache<CacheKey, CachedResponse>>>,
}

impl<S> tower::Service<RequestPacket> for RpcCacheService<S>
where
    S: tower::Service<RequestPacket, Response = ResponsePacket>,
{
    type Response = ResponsePacket;
    type Error = S::Error;
    type Future = /* ... */;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, req: RequestPacket) -> Self::Future {
        let method = req.method();
        let params = req.params_bytes();

        // Check cache
        if Self::is_cacheable(method, params) {
            let key = Self::cache_key(method, params);

            if let Some(cached) = self.cache.borrow_mut().get(&key) {
                // Return cached response
                return Box::pin(async move {
                    Ok(ResponsePacket::from_json(&cached.data))
                });
            }
        }

        // Not cached, make request
        let cache = self.cache.clone();
        let fut = self.inner.call(req);

        Box::pin(async move {
            let response = fut.await?;

            // Cache the response
            if Self::is_cacheable(method, params) && response.is_success() {
                let key = Self::cache_key(method, params);
                cache.borrow_mut().put(key, CachedResponse {
                    data: response.to_json(),
                    cached_at: Instant::now(),
                });
            }

            Ok(response)
        })
    }
}
```

### 2.2 Request Deduplication Layer

```rust
/// Deduplicates identical in-flight requests
///
/// If two components request the same data simultaneously,
/// only one RPC call is made and both receive the result.
pub struct DeduplicationLayer {
    in_flight: Rc<RefCell<HashMap<RequestKey, InFlightRequest>>>,
}

#[derive(Clone, Hash, PartialEq, Eq)]
struct RequestKey {
    method: String,
    params_hash: B256,
}

struct InFlightRequest {
    waiters: Vec<oneshot::Sender<ResponsePacket>>,
}

impl<S> tower::Layer<S> for DeduplicationLayer {
    type Service = DeduplicationService<S>;

    fn layer(&self, inner: S) -> Self::Service {
        DeduplicationService {
            inner,
            in_flight: self.in_flight.clone(),
        }
    }
}

impl<S> tower::Service<RequestPacket> for DeduplicationService<S>
where
    S: tower::Service<RequestPacket, Response = ResponsePacket>,
{
    // ... implementation similar to QueryClient's deduplication
}
```

---

## Part 3: Integration

### 3.1 Provider Setup

Following the pattern from ARCHITECTURE_PLAN.md, provider creation happens in `AccountState.finalize_connection`:

```rust
// In AccountState
async fn finalize_connection<C, F, S>(
    &self,
    connector: Arc<C>,
    address: Address,
    rpc_url_fn: F,
    storage: Option<&S>,
    rpc_cache: &RpcCacheLayer,      // NEW: Pass cache layer
    dedup_layer: &DeduplicationLayer, // NEW: Pass dedup layer
) -> Result<(), AccountError>
where
    C: AccountConnector + 'static,
    F: Fn(Chain) -> Option<String> + Clone + 'static,
    S: Storage + ?Sized,
{
    let chain = connector.chain().await?;
    let rpc_url = rpc_url_fn(chain)?;

    let wallet_layer = connector.wallet_layer();
    let url: reqwest::Url = rpc_url.parse()?;

    // Build provider with cache layers
    let provider = ProviderBuilder::new()
        .layer(rpc_cache.clone())      // Cache RPC responses
        .layer(dedup_layer.clone())    // Deduplicate parallel requests
        .layer(wallet_layer)           // Route wallet ops to EIP-1193
        .connect_http(url);

    let provider: AccountProvider = Arc::new(provider);

    // ... rest of finalize_connection
}
```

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
├── provider/                 # NEW: Provider layers
│   ├── mod.rs
│   ├── rpc_cache.rs         # RpcCacheLayer (WASM-compatible)
│   └── dedup.rs             # DeduplicationLayer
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

1. **Phase 1: QueryClient Core**
   - [ ] QueryKey enum
   - [ ] CacheEntry, QueryState, QueryOptions types
   - [ ] QueryClient basic implementation (get, set, invalidate)
   - [ ] In-flight request tracking for deduplication
   - [ ] Provide via NexumKitProvider context

2. **Phase 2: use_query Hook**
   - [ ] Basic hook with caching
   - [ ] Request deduplication (wait for in-flight)
   - [ ] Stale-while-revalidate pattern
   - [ ] Manual refetch callback

3. **Phase 3: Provider Layers**
   - [ ] RpcCacheLayer (WASM-compatible, LRU, block-aware)
   - [ ] DeduplicationLayer for RPC requests
   - [ ] Integration with AccountState provider creation

4. **Phase 4: Context Functions (Breaking Change)**
   - [ ] Create `context/` module with new API
   - [ ] Implement `balance()` using QueryCache
   - [ ] Implement `ens_name()` using QueryCache
   - [ ] Implement `ens_avatar()` using QueryCache
   - [ ] Remove old `hooks/` module (breaking change)

5. **Phase 5: Cache Invalidation**
   - [ ] Invalidate on chain switch
   - [ ] Invalidate on account change
   - [ ] Invalidate after transaction sent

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
