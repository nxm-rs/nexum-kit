//! Query cache for async data fetching with caching and deduplication.
//!
//! This module re-exports lattice crates and provides NexumKit-specific
//! helpers for Ethereum query caching.
//!
//! # Architecture
//!
//! The query cache is provided as context by `NexumKitProvider` and used by
//! context functions like `balance()`, `ens_name()`, etc.
//!
//! # Example
//!
//! ```rust,ignore
//! use nexum_kit::query::{query, EthQueryKey, QueryOptions};
//! use lattice_leptos::QueryStateExt;
//!
//! let balance = query(
//!     move || Some(EthQueryKey::Balance { chain_id: 1, address: addr.get()? }),
//!     move |key| async move {
//!         let EthQueryKey::Balance { address, .. } = key else { unreachable!() };
//!         provider.get_balance(address).await.map_err(QueryError::rpc)
//!     },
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

use leptos::prelude::*;

// Re-export from lattice-core (Ethereum-specific types)
pub use lattice_core::{EthQueryCacheExt, EthQueryCache, EthQueryKey};

// Re-export from lattice-query (framework-agnostic cache)
pub use lattice_query::{CacheEntry, QueryCache, QueryError, QueryKey, QueryOptions};

// Re-export from lattice-leptos (Leptos bindings)
pub use lattice_leptos::{
    query, eth_query, eth_query_global,
    LeptosQueryState, QueryState, QueryStateExt,
    eth_query_cache,
};

/// Get the Ethereum QueryCache from context.
///
/// Alias for `eth_query_cache()` from lattice-leptos.
/// Panics if no cache has been provided via `provide_query_cache`.
pub fn query_cache() -> EthQueryCache {
    eth_query_cache()
}

/// Provide Ethereum QueryCache to the context.
///
/// Call this in NexumKitProvider to make the cache available.
pub fn provide_query_cache() -> EthQueryCache {
    let cache = EthQueryCache::new();
    provide_context(cache.clone());
    cache
}
