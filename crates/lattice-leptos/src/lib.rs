//! Leptos bindings for lattice - reactive Ethereum data access.
//!
//! This crate provides Leptos-specific implementations of the lattice-query
//! traits, enabling reactive Ethereum applications with automatic caching
//! and stale-while-revalidate semantics.
//!
//! # Key Components
//!
//! - [`query`]: Create a cached query with reactive signals
//! - [`LeptosQueryState`]: Leptos implementation of `QueryState`
//! - [`provide_query_cache`]: Set up the cache in Leptos context
//!
//! # Example
//!
//! ```rust,ignore
//! use lattice_leptos::{query, LeptosQueryState, provide_query_cache};
//! use lattice_query::{QueryCache, QueryOptions, QueryStateExt};
//!
//! // In your root component
//! provide_query_cache::<MyQueryKey>();
//!
//! // Create a query
//! let balance: LeptosQueryState<U256> = query(
//!     move || Some(MyQueryKey::Balance { address: addr.get()? }),
//!     move |key| async move { fetch_balance(key).await },
//!     QueryOptions::volatile(),
//! );
//!
//! view! {
//!     <Show when=move || balance.is_loading()>
//!         "Loading..."
//!     </Show>
//!     {move || balance.data().get().map(|b| format!("{} ETH", b))}
//! }
//! ```

mod state;

use std::future::Future;

use leptos::prelude::*;
use wasm_bindgen_futures::spawn_local;

use lattice_query::{QueryCache, QueryError, QueryKey, QueryOptions, MemoryStorage};

pub use state::LeptosQueryState;

// Re-export core types for convenience
pub use lattice_core::{LatticeAdapter, Provider, Address, Chain, U256};
pub use lattice_query::{
    CacheEntry, CacheStorage, QueryError as LatticeQueryError,
    QueryKey as LatticeQueryKey, QueryOptions as LatticeQueryOptions,
    QueryState, QueryStateExt,
};

/// Type alias for the default Leptos query cache.
pub type LeptosQueryCache<K> = QueryCache<K, MemoryStorage<K>>;

/// Get the QueryCache from Leptos context.
///
/// Panics if no cache has been provided via `provide_query_cache`.
pub fn query_cache<K: QueryKey>() -> LeptosQueryCache<K> {
    expect_context::<LeptosQueryCache<K>>()
}

/// Provide a QueryCache to the Leptos context.
///
/// Call this in your root component to make the cache available to all queries.
///
/// # Example
///
/// ```rust,ignore
/// #[component]
/// fn App() -> impl IntoView {
///     provide_query_cache::<MyQueryKey>();
///     // ...
/// }
/// ```
pub fn provide_query_cache<K: QueryKey>() -> LeptosQueryCache<K> {
    let cache = QueryCache::new();
    provide_context(cache.clone());
    cache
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
///     move || Some(MyKey::Balance { address: addr.get()? }),
///     move |key| async move {
///         let MyKey::Balance { address } = key else { unreachable!() };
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

    // Create signals for the query state
    let data = RwSignal::new(None::<T>);
    let is_fetching = RwSignal::new(false);
    let is_stale = RwSignal::new(false);
    let error = RwSignal::new(None::<QueryError>);

    // Store options and cache for use in closures
    let options_stored = StoredValue::new(options);
    let cache_stored = StoredValue::new(cache);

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
            let options = options_stored.get_value();

            // Deduplication: skip if already fetching this key
            if cache.is_fetching(&key) {
                tracing::debug!(target: "lattice_leptos::query", "deduplicated");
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
