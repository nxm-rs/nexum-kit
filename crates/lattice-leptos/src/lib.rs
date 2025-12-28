//! Leptos bindings for lattice - reactive Ethereum data access.
//!
//! This crate provides Leptos-specific implementations for building reactive
//! Ethereum applications with automatic caching and stale-while-revalidate semantics.
//!
//! # Usage
//!
//! ```text
//! LatticeProvider    // Wallet state + query cache
//!   └── App          // Your application
//! ```
//!
//! # Key Components
//!
//! - [`provider::LatticeProvider`]: Core wallet state and query cache provider
//! - [`query`]: Create a cached query with reactive signals
//! - [`LeptosQueryState`]: Reactive query result type
//! - [`context`]: Context functions (balance, ens_name, etc.)
//!
//! # Example
//!
//! ```rust,ignore
//! use lattice_leptos::provider::{LatticeProvider, LatticeConfig, ChainConfig};
//! use lattice_leptos::context::{balance, ens_name};
//!
//! #[component]
//! fn App() -> impl IntoView {
//!     let config = LatticeConfig::builder()
//!         .chain(ChainConfig::mainnet())
//!         .auto_reconnect(true)
//!         .build();
//!
//!     view! {
//!         <LatticeProvider config=config>
//!             <MyApp />
//!         </LatticeProvider>
//!     }
//! }
//!
//! #[component]
//! fn MyApp() -> impl IntoView {
//!     let state = lattice_state();
//!     let bal = balance(state.address.into()).build();
//!
//!     view! {
//!         <Show when=move || bal.is_loading()>
//!             "Loading..."
//!         </Show>
//!         {move || bal.data().get().map(|b| format!("{} ETH", b))}
//!     }
//! }
//! ```

pub mod auth;
pub mod context;
mod provider;
mod state;
mod subscribers;

use std::future::Future;

use leptos::prelude::*;
use wasm_bindgen_futures::spawn_local;

use lattice_query::{QueryCache, QueryError, QueryKey, QueryOptions, MemoryStorage};

pub use state::LeptosQueryState;
pub use subscribers::FetchSubscribers;

// Re-export provider types (Leptos-specific)
pub use provider::{
    LatticeProvider, LatticeState,
    lattice_state, try_lattice_state,
    lattice_config, lattice_config_stored,
    eth_query_cache,
};

// Re-export core types from lattice-core
pub use lattice_core::{
    LatticeConfig, LatticeConfigBuilder, ChainConfig,
    ConnectionStatus, LatticeError, AccountState,
};

// Re-export auth types
pub use lattice_core::auth::{AuthenticationStatus, AuthenticationAdapter, CreateMessageArgs, AuthError, SiweMessage};
pub use auth::{AuthenticationProvider, AuthContext, auth_context, try_auth_context, auth_status, is_authenticated, is_auth_loading, is_unauthenticated, sign_in, sign_out};

// Re-export core types for convenience
pub use lattice_core::{Provider, Address, Chain, U256, DynProvider};
pub use lattice_core::{ContractCallArgs, RawContractCallArgs};
pub use lattice_core::queries::{
    // Core trait
    EthQuery,
    // Balance
    BalanceQuery,
    // Block
    BlockNumberQuery, BlockQuery, BlockTransactionCountQuery,
    // Gas
    GasPriceQuery, EstimateGasQuery,
    // Transaction
    TransactionCountQuery, TransactionQuery, TransactionReceiptQuery, TransactionConfirmationsQuery,
    // Storage
    StorageAtQuery, BytecodeQuery, ProofQuery,
    // Contract
    ReadContractQuery, ReadContractRawQuery,
    // ENS
    EnsNameQuery, EnsAddressQuery, EnsAvatarQuery, EnsResolverQuery, EnsTextQuery,
};
pub use lattice_query::{
    CacheEntry, CacheStorage, QueryError as LatticeQueryError,
    QueryKey as LatticeQueryKey, QueryOptions as LatticeQueryOptions,
    QueryState, QueryStateExt,
};

/// Type alias for the default Leptos query cache.
pub type LeptosQueryCache<K> = QueryCache<K, MemoryStorage<K>>;

/// Get a generic QueryCache from Leptos context.
///
/// For the Ethereum-specific cache, use `eth_query_cache()` instead.
pub fn query_cache<K: QueryKey>() -> LeptosQueryCache<K> {
    expect_context::<LeptosQueryCache<K>>()
}

/// Provide a generic QueryCache to the Leptos context.
///
/// For Ethereum applications, use `QueryCacheProvider` instead.
pub fn provide_query_cache<K: QueryKey>() -> LeptosQueryCache<K> {
    let cache = QueryCache::new();
    provide_context(cache.clone());
    cache
}

/// Get or create FetchSubscribers from Leptos context.
///
/// This lazily creates subscribers on first use and shares them via context.
/// No external setup required.
fn fetch_subscribers<K: QueryKey>() -> FetchSubscribers<K> {
    use_context::<FetchSubscribers<K>>().unwrap_or_else(|| {
        let subscribers = FetchSubscribers::new();
        provide_context(subscribers.clone());
        subscribers
    })
}

/// Create a cached query with automatic fetching and stale-while-revalidate.
///
/// This is the primary way to fetch data in lattice-leptos. It handles:
/// - Caching by key
/// - Request deduplication
/// - Stale-while-revalidate (shows old data while fetching new)
/// - Automatic refetch when key changes
///
/// # Arguments
///
/// * `key_fn` - Function returning the query key, or `None` to disable the query
/// * `fetch_fn` - Async function to fetch the data
/// * `options` - Query options (stale time, cache time, etc.)
///
/// # Returns
///
/// A [`LeptosQueryState`] implementing `QueryState` with reactive signals.
///
/// # Example
///
/// ```rust,ignore
/// let balance = query(
///     move || Some(EthQueryKey::Balance { chain_id: 1, address: addr.get()? }),
///     move |key| async move {
///         let EthQueryKey::Balance { address, .. } = key else { unreachable!() };
///         provider.get_balance(address).await.map_err(QueryError::rpc)
///     },
///     QueryOptions::volatile(),
/// );
/// ```
pub fn query<T, K, KeyFn, FetchFn, Fut>(
    key_fn: KeyFn,
    fetch_fn: FetchFn,
    options: QueryOptions,
) -> LeptosQueryState<T>
where
    T: Clone + Send + Sync + 'static,
    K: QueryKey,
    KeyFn: Fn() -> Option<K> + Clone + Send + Sync + 'static,
    FetchFn: Fn(K) -> Fut + Clone + Send + Sync + 'static,
    Fut: Future<Output = Result<T, QueryError>> + 'static,
{
    let cache = query_cache::<K>();
    let subscribers = fetch_subscribers::<K>();

    // Create signals for the query state
    let data = RwSignal::new(None::<T>);
    let is_fetching = RwSignal::new(false);
    let is_stale = RwSignal::new(false);
    let error = RwSignal::new(None::<QueryError>);

    // SYNC: Check cache immediately on creation to populate data without waiting for Effect
    // This is critical for components created inside reactive closures where Effects
    // might not run immediately or in the expected reactive context
    if let Some(key) = key_fn() {
        if let Some(entry) = cache.get::<T>(&key) {
            tracing::debug!(target: "lattice_leptos::query", "sync cache hit on creation");
            data.set(Some(entry.data.clone()));
            is_stale.set(entry.is_stale());
        }
    }

    // Store options, cache, and subscribers for use in closures
    let options_stored = StoredValue::new(options);
    let cache_stored = StoredValue::new(cache);
    let subscribers_stored = StoredValue::new(subscribers);

    // Create the refetch callback
    let refetch = Callback::new({
        let key_fn = key_fn.clone();
        let fetch_fn = fetch_fn.clone();

        move |_: ()| {
            let Some(key) = key_fn() else {
                tracing::trace!(target: "lattice_leptos::query", "refetch called but key is None");
                return;
            };

            let cache = cache_stored.get_value();
            let subscribers = subscribers_stored.get_value();
            let options = options_stored.get_value();

            // Deduplication: if already fetching this key, subscribe to be notified when done
            if cache.is_fetching(&key) {
                tracing::debug!(target: "lattice_leptos::query", "deduplicated, subscribing to in-flight request");
                is_fetching.set(true);

                // Subscribe to be notified when the original fetch completes
                // The callback reads from cache (no data passed through) to get the result
                let cache_for_callback = cache.clone();
                let key_for_callback = key.clone();
                subscribers.subscribe(key, move || {
                    // Read result from cache
                    if let Some(entry) = cache_for_callback.get::<T>(&key_for_callback) {
                        tracing::debug!(target: "lattice_leptos::query", "subscriber received data from cache");
                        data.set(Some(entry.data.clone()));
                        error.set(None);
                        is_stale.set(entry.is_stale());
                    } else {
                        // Original request failed or didn't cache - check if still no data
                        tracing::debug!(target: "lattice_leptos::query", "subscriber: no data in cache after notification");
                    }
                    is_fetching.set(false);
                });
                return;
            }

            tracing::info!(target: "lattice_leptos::query", "fetching");

            // Mark as fetching
            cache.mark_fetching(key.clone());
            is_fetching.set(true);

            let fetch_fn = fetch_fn.clone();
            let key_clone = key.clone();

            spawn_local(async move {
                let result = fetch_fn(key_clone.clone()).await;

                match result {
                    Ok(value) => {
                        tracing::info!(target: "lattice_leptos::query", "success");
                        cache.set(key_clone.clone(), value.clone(), &options);
                        data.set(Some(value));
                        error.set(None);
                        is_stale.set(false);
                    }
                    Err(ref e) => {
                        tracing::warn!(target: "lattice_leptos::query", error = ?e, "query failed");
                        error.set(Some(e.clone()));
                    }
                }

                // Mark fetch complete
                cache.mark_complete(&key_clone);
                is_fetching.set(false);

                // Notify all subscribers waiting for this key
                subscribers.notify(&key_clone);
            });
        }
    });

    // Store refetch for the effect
    let refetch_stored = StoredValue::new(refetch.clone());

    // Effect to handle key changes and initial fetch
    Effect::new({
        let key_fn = key_fn.clone();

        move |_| {
            let Some(key) = key_fn() else {
                // No key = disabled query, clear data
                tracing::trace!(target: "lattice_leptos::query", "query disabled, clearing state");
                data.set(None);
                error.set(None);
                is_fetching.set(false);
                is_stale.set(false);
                return;
            };

            tracing::debug!(target: "lattice_leptos::query", "effect triggered");
            let cache = cache_stored.get_value();

            // Check cache first
            if let Some(entry) = cache.get::<T>(&key) {
                // We have cached data
                data.set(Some(entry.data.clone()));
                error.set(None);

                // Check if stale - if so, trigger background refetch
                if entry.is_stale() {
                    tracing::debug!(target: "lattice_leptos::query", "using stale data, refetching");
                    is_stale.set(true);
                    refetch_stored.get_value().run(());
                } else {
                    tracing::debug!(target: "lattice_leptos::query", "using fresh cache");
                    is_stale.set(false);
                }
            } else {
                // Not in cache, need to fetch
                tracing::debug!(target: "lattice_leptos::query", "cache miss, fetching");
                refetch_stored.get_value().run(());
            }
        }
    });

    LeptosQueryState::new(data, is_fetching, is_stale, error, refetch)
}

/// Create a cached Ethereum query using the core query structs.
///
/// This is the recommended way to create Ethereum queries. It uses the
/// [`EthQuery`] trait implementations from `lattice-core` which provide:
/// - Standardized cache keys
/// - Correct query options
/// - Type-safe fetch implementation
///
/// # Arguments
///
/// * `q` - The query struct (e.g., `BalanceQuery`, `BlockNumberQuery`)
/// * `args` - Signal containing the query arguments, or `None` to disable
///
/// # Returns
///
/// A [`LeptosQueryState`] with the query result.
///
/// # Example
///
/// ```rust,ignore
/// use lattice_leptos::{eth_query, BalanceQuery};
///
/// let address = Signal::derive(move || state.address.get());
/// let balance = eth_query(BalanceQuery, address);
///
/// view! {
///     {move || balance.data().get().map(|b| format!("{} ETH", b))}
/// }
/// ```
pub fn eth_query<Q>(
    q: Q,
    args: Signal<Option<Q::Args>>,
) -> LeptosQueryState<Q::Output>
where
    Q: EthQuery,
{
    use lattice_core::EthQueryKey;

    let state = lattice_state();
    let query_stored = StoredValue::new(q);

    query(
        move || {
            let args = args.get()?;
            let chain = state.chain.get();
            let chain_id = chain.map(|c| c.id()).unwrap_or(1);
            let q = query_stored.get_value();
            Some(q.key(&args, chain_id))
        },
        move |_key: EthQueryKey| {
            let provider = state.provider.get_untracked();
            let args = args.get_untracked();
            let q = query_stored.get_value();

            async move {
                let args = args.ok_or(QueryError::InvalidKey)?;
                let provider = provider.ok_or(QueryError::NotConnected)?;
                q.fetch(args, provider).await
            }
        },
        query_stored.get_value().options(),
    )
}

/// Create a cached Ethereum query that doesn't require a connected wallet.
///
/// Use this for queries like ENS that create their own provider internally
/// and don't depend on the user's wallet connection.
///
/// # Arguments
///
/// * `q` - The query struct (e.g., `EnsNameQuery`, `EnsAddressQuery`)
/// * `args` - Signal containing the query arguments, or `None` to disable
///
/// # Returns
///
/// A [`LeptosQueryState`] with the query result.
///
/// # Example
///
/// ```rust,ignore
/// use lattice_leptos::{eth_query_global, EnsNameQuery};
///
/// let address = Signal::derive(move || Some(my_address));
/// let ens = eth_query_global(EnsNameQuery::default(), address);
/// ```
pub fn eth_query_global<Q>(
    q: Q,
    args: Signal<Option<Q::Args>>,
) -> LeptosQueryState<Q::Output>
where
    Q: EthQuery,
{
    use lattice_core::EthQueryKey;
    use alloy::providers::ProviderBuilder;

    let query_stored = StoredValue::new(q);

    query(
        move || {
            let args = args.get()?;
            // Global queries don't depend on chain (e.g., ENS is always mainnet)
            let q = query_stored.get_value();
            Some(q.key(&args, 1))
        },
        move |_key: EthQueryKey| {
            let args = args.get_untracked();
            let q = query_stored.get_value();

            async move {
                let args = args.ok_or(QueryError::InvalidKey)?;
                // Create a minimal provider for type satisfaction.
                // Queries like ENS create their own internal provider anyway.
                let provider = ProviderBuilder::new()
                    .connect("https://eth.merkle.io")
                    .await
                    .map_err(|e| QueryError::Rpc(e.to_string()))?
                    .erased();
                q.fetch(args, provider).await
            }
        },
        query_stored.get_value().options(),
    )
}
