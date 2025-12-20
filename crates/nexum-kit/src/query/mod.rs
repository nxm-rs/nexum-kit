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
//! use nexum_kit::query::{query, QueryKey, QueryOptions, QueryState};
//!
//! // Low-level query (most users should use balance(), ens_name(), etc.)
//! let balance: QueryState<U256> = query(
//!     move || Some(QueryKey::Balance { chain_id: 1, address: addr.get()? }),
//!     move |key| async move {
//!         let QueryKey::Balance { address, .. } = key else { unreachable!() };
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

mod cache;
mod error;
mod key;
mod state;

pub use cache::QueryCache;
pub use error::QueryError;
pub use key::QueryKey;
pub use state::{CacheEntry, QueryOptions, QueryState};

use std::future::Future;

use leptos::prelude::*;
use wasm_bindgen_futures::spawn_local;

/// Get the QueryCache from context.
pub fn query_cache() -> QueryCache {
    expect_context::<QueryCache>()
}

/// Provide QueryCache to the context.
pub fn provide_query_cache() -> QueryCache {
    let cache = QueryCache::new();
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
/// - **Caching**: Results are cached by `QueryKey`
/// - **Deduplication**: Parallel requests for the same key share a single fetch
/// - **Stale-while-revalidate**: Returns stale data immediately while refetching
/// - **Manual refetch**: Call `state.refetch()` to force a refresh
///
/// # Example
///
/// ```rust,ignore
/// let balance = query(
///     move || Some(QueryKey::Balance { chain_id: 1, address: addr.get()? }),
///     move |key| async move {
///         let QueryKey::Balance { address, .. } = key else { unreachable!() };
///         provider.get_balance(address).await.map_err(|e| QueryError::Rpc(e.to_string()))
///     },
///     QueryOptions::volatile(),
/// );
/// ```
pub fn query<T, K, F, Fut>(
    key_fn: K,
    fetch_fn: F,
    options: QueryOptions,
) -> QueryState<T>
where
    T: Clone + Send + Sync + 'static,
    K: Fn() -> Option<QueryKey> + Clone + Send + Sync + 'static,
    F: Fn(QueryKey) -> Fut + Clone + Send + Sync + 'static,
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
                log::trace!("[Query] refetch called but key_fn returned None");
                return;
            };

            let cache = cache_stored.get_value();
            let options = options_stored.get_value();

            // Deduplication: skip if already fetching this key
            if cache.is_fetching(&key) {
                log::debug!("[Query] DEDUPE: skipping duplicate fetch for {:?}", key);
                return;
            }

            log::info!("[Query] FETCHING: {:?}", key);

            // Mark as fetching
            cache.mark_fetching(key.clone());
            is_fetching.set(true);

            let fetch_fn = fetch_fn.clone();
            let key_clone = key.clone();

            spawn_local(async move {
                let result = fetch_fn(key_clone.clone()).await;

                match result {
                    Ok(value) => {
                        log::info!("[Query] SUCCESS: {:?}", key_clone);
                        // Cache the result
                        cache.set(key_clone.clone(), value.clone(), &options);
                        data.set(Some(value));
                        error.set(None);
                        is_stale.set(false);
                    }
                    Err(e) => {
                        log::warn!("[Query] ERROR: {:?} - {:?}", key_clone, e);
                        error.set(Some(e));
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
                log::trace!("[Query] Effect: key_fn returned None, clearing state");
                data.set(None);
                error.set(None);
                is_fetching.set(false);
                is_stale.set(false);
                return;
            };

            log::debug!("[Query] Effect triggered for key: {:?}", key);
            let cache = cache_stored.get_value();

            // Check cache first
            if let Some(entry) = cache.get::<T>(&key) {
                // We have cached data
                data.set(Some(entry.data.clone()));
                error.set(None);

                // Check if stale - if so, trigger background refetch
                if entry.is_stale() {
                    log::debug!("[Query] Using stale data, triggering background refetch: {:?}", key);
                    is_stale.set(true);
                    refetch_stored.get_value().run(());
                } else {
                    log::debug!("[Query] Using fresh cached data: {:?}", key);
                    is_stale.set(false);
                }
            } else {
                // Not in cache, need to fetch
                log::debug!("[Query] No cache entry, fetching: {:?}", key);
                // Don't clear data here - keep stale data visible during refetch
                refetch_stored.get_value().run(());
            }
        }
    });

    QueryState::new(data, is_fetching, is_stale, error, refetch)
}
