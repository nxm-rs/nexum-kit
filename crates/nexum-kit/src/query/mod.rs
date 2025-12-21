//! Query cache for async data fetching with caching and deduplication.
//!
//! This module provides a TanStack-Query-like caching layer for NexumKit,
//! enabling efficient data fetching with stale-while-revalidate semantics.
//!
//! # Architecture
//!
//! The query cache is provided as context by `NexumKitProvider` and used by
//! context functions like `balance()`, `ens_name()`, etc.
//!
//! # Example
//!
//! ```rust,ignore
//! use nexum_kit::query::{query, EthQueryKey, QueryOptions, QueryState};
//!
//! // Low-level query (most users should use balance(), ens_name(), etc.)
//! let balance: QueryState<U256> = query(
//!     move || Some(EthQueryKey::Balance { chain_id: 1, address: addr.get()? }),
//!     move |key| async move {
//!         let EthQueryKey::Balance { address, .. } = key else { unreachable!() };
//!         provider.get_balance(address).await.map_err(|e| QueryError::Rpc(e.to_string()))
//!     },
//!     QueryOptions::volatile(),
//! );
//!
//! view! {
//!     <Show when=move || balance.is_loading()>
//!         "Loading..."
//!     </Show>
//!     {move || balance.data.get().map(|b| format!("{} ETH", b))}
//! }
//! ```

mod key;
mod state;

// Re-export from lattice-query (framework-agnostic cache)
pub use lattice_query::{CacheEntry, QueryCache, QueryError, QueryKey, QueryOptions};

// Ethereum-specific key type and helpers
pub use key::{EthQueryCacheExt, EthQueryKey};

// Leptos-specific query state
pub use state::QueryState;

use std::future::Future;

use leptos::prelude::*;
use wasm_bindgen_futures::spawn_local;

/// Type alias for the Ethereum query cache used in NexumKit.
pub type EthQueryCache = QueryCache<EthQueryKey>;

/// Get the QueryCache from context.
pub fn query_cache() -> EthQueryCache {
    expect_context::<EthQueryCache>()
}

/// Provide QueryCache to the context.
pub fn provide_query_cache() -> EthQueryCache {
    let cache = EthQueryCache::new();
    provide_context(cache.clone());
    cache
}

/// Create a cached query with automatic fetching and stale-while-revalidate.
///
/// This is the low-level query primitive. Most users should use the specialized
/// context functions like `balance()`, `ens_name()`, etc.
///
/// # Arguments
///
/// * `key_fn` - Function returning the query key, or `None` to disable the query
/// * `fetch_fn` - Async function to fetch the data
/// * `options` - Query options (stale time, cache time, etc.)
///
/// # Returns
///
/// A `QueryState<T>` with reactive signals for data, loading state, and errors.
///
/// # Features
///
/// - **Caching**: Results are cached by `EthQueryKey`
/// - **Deduplication**: Parallel requests for the same key share a single fetch
/// - **Stale-while-revalidate**: Returns stale data immediately while refetching
/// - **Manual refetch**: Call `state.refetch()` to force a refresh
///
/// # Example
///
/// ```rust,ignore
/// let balance = query(
///     move || Some(EthQueryKey::Balance { chain_id: 1, address: addr.get()? }),
///     move |key| async move {
///         let EthQueryKey::Balance { address, .. } = key else { unreachable!() };
///         provider.get_balance(address).await.map_err(|e| QueryError::Rpc(e.to_string()))
///     },
///     QueryOptions::volatile(),
/// );
/// ```
pub fn query<T, K, F, Fut>(key_fn: K, fetch_fn: F, options: QueryOptions) -> QueryState<T>
where
    T: Clone + Send + Sync + 'static,
    K: Fn() -> Option<EthQueryKey> + Clone + Send + Sync + 'static,
    F: Fn(EthQueryKey) -> Fut + Clone + Send + Sync + 'static,
    Fut: Future<Output = Result<T, QueryError>> + 'static,
{
    let cache = query_cache();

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
                tracing::trace!(target: "nexum_kit::query", "refetch called but key is None");
                return;
            };

            let cache = cache_stored.get_value();
            let options = options_stored.get_value();

            // Deduplication: skip if already fetching this key
            if cache.is_fetching(&key) {
                tracing::debug!(target: "nexum_kit::query", ?key, "deduplicated");
                return;
            }

            tracing::info!(target: "nexum_kit::query", ?key, "fetching");

            // Mark as fetching
            cache.mark_fetching(key.clone());
            is_fetching.set(true);

            let fetch_fn = fetch_fn.clone();
            let key_clone = key.clone();

            spawn_local(async move {
                let result = fetch_fn(key_clone.clone()).await;

                match result {
                    Ok(value) => {
                        tracing::info!(target: "nexum_kit::query", key = ?key_clone, "success");
                        // Cache the result
                        cache.set(key_clone.clone(), value.clone(), &options);
                        data.set(Some(value));
                        error.set(None);
                        is_stale.set(false);
                    }
                    Err(ref e) => {
                        tracing::warn!(target: "nexum_kit::query", key = ?key_clone, error = ?e, "query failed");
                        error.set(Some(e.clone()));
                    }
                }

                // Mark fetch complete
                cache.mark_complete(&key_clone);
                is_fetching.set(false);
            });
        }
    });

    // Store refetch for the QueryState
    let refetch_stored = StoredValue::new(refetch.clone());

    // Effect to handle key changes and initial fetch
    Effect::new({
        let key_fn = key_fn.clone();

        move |_| {
            let Some(key) = key_fn() else {
                // No key = disabled query, clear data
                tracing::trace!(target: "nexum_kit::query", "query disabled, clearing state");
                data.set(None);
                error.set(None);
                is_fetching.set(false);
                is_stale.set(false);
                return;
            };

            tracing::debug!(target: "nexum_kit::query", ?key, "effect triggered");
            let cache = cache_stored.get_value();

            // Check cache first
            if let Some(entry) = cache.get::<T>(&key) {
                // We have cached data
                data.set(Some(entry.data.clone()));
                error.set(None);

                // Check if stale - if so, trigger background refetch
                if entry.is_stale() {
                    tracing::debug!(target: "nexum_kit::query", ?key, "using stale data, refetching");
                    is_stale.set(true);
                    refetch_stored.get_value().run(());
                } else {
                    tracing::debug!(target: "nexum_kit::query", ?key, "using fresh cache");
                    is_stale.set(false);
                }
            } else {
                // Not in cache, need to fetch
                tracing::debug!(target: "nexum_kit::query", ?key, "cache miss, fetching");
                // Don't clear data here - keep stale data visible during refetch
                refetch_stored.get_value().run(());
            }
        }
    });

    QueryState::new(data, is_fetching, is_stale, error, refetch)
}
