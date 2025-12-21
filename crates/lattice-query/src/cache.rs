//! QueryCache implementation for caching async query results.

use std::any::Any;
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use alloy_primitives::Address;

use crate::entry::CacheEntry;
use crate::error::QueryError;
use crate::key::QueryKey;
use crate::options::QueryOptions;

/// Thread-safe cache entry wrapper.
/// We use Box<dyn Any + Send + Sync> for type-erased storage.
type CacheValue = Box<dyn Any + Send + Sync>;

/// Central query cache manager.
///
/// Manages all cached queries with stale-while-revalidate semantics.
/// This replaces TanStack Query in the React/RainbowKit stack.
///
/// The cache is thread-safe (Send + Sync) for use across async boundaries.
#[derive(Clone)]
pub struct QueryCache {
    /// The cache store (type-erased for flexibility).
    cache: Arc<RwLock<HashMap<QueryKey, CacheValue>>>,

    /// Track in-flight requests for deduplication.
    in_flight: Arc<RwLock<HashMap<QueryKey, InFlightState>>>,

    /// Default options for queries.
    default_options: QueryOptions,
}

/// State of an in-flight request.
#[derive(Clone, Debug, Default)]
struct InFlightState {
    /// Number of subscribers waiting for this request.
    subscriber_count: usize,
}

impl Default for QueryCache {
    fn default() -> Self {
        Self::new()
    }
}

impl QueryCache {
    /// Create a new QueryCache.
    pub fn new() -> Self {
        Self {
            cache: Arc::new(RwLock::new(HashMap::new())),
            in_flight: Arc::new(RwLock::new(HashMap::new())),
            default_options: QueryOptions::default(),
        }
    }

    /// Create a new QueryCache with custom default options.
    pub fn with_options(options: QueryOptions) -> Self {
        Self {
            cache: Arc::new(RwLock::new(HashMap::new())),
            in_flight: Arc::new(RwLock::new(HashMap::new())),
            default_options: options,
        }
    }

    /// Get the default options.
    pub fn default_options(&self) -> &QueryOptions {
        &self.default_options
    }

    /// Get cached data if available and not expired.
    pub fn get<T: Clone + Send + Sync + 'static>(&self, key: &QueryKey) -> Option<CacheEntry<T>> {
        let cache = self.cache.read().ok()?;
        let entry = cache
            .get(key)
            .and_then(|entry| entry.downcast_ref::<CacheEntry<T>>());

        match entry {
            Some(entry) if entry.is_expired() => {
                tracing::debug!(target: "lattice_query::cache", ?key, "cache expired");
                None
            }
            Some(entry) => {
                let stale = entry.is_stale();
                tracing::debug!(target: "lattice_query::cache", ?key, stale, "cache hit");
                Some(entry.clone())
            }
            None => {
                tracing::debug!(target: "lattice_query::cache", ?key, "cache miss");
                None
            }
        }
    }

    /// Set cached data.
    pub fn set<T: Clone + Send + Sync + 'static>(
        &self,
        key: QueryKey,
        data: T,
        options: &QueryOptions,
    ) {
        tracing::debug!(
            target: "lattice_query::cache",
            ?key,
            stale_time = ?options.stale_time,
            cache_time = ?options.cache_time,
            "cache set"
        );
        let entry = CacheEntry::new(data, options);
        if let Ok(mut cache) = self.cache.write() {
            cache.insert(key, Box::new(entry) as CacheValue);
        }
    }

    /// Check if a key exists in the cache (even if expired).
    pub fn contains(&self, key: &QueryKey) -> bool {
        self.cache
            .read()
            .map(|c| c.contains_key(key))
            .unwrap_or(false)
    }

    /// Invalidate a specific query.
    pub fn invalidate(&self, key: &QueryKey) {
        tracing::debug!(target: "lattice_query::cache", ?key, "invalidate");
        if let Ok(mut cache) = self.cache.write() {
            cache.remove(key);
        }
    }

    /// Invalidate queries matching a predicate.
    pub fn invalidate_matching<F>(&self, predicate: F)
    where
        F: Fn(&QueryKey) -> bool,
    {
        if let Ok(mut cache) = self.cache.write() {
            let keys_to_remove: Vec<_> = cache
                .keys()
                .filter(|k| predicate(k))
                .cloned()
                .collect();

            if !keys_to_remove.is_empty() {
                tracing::debug!(
                    target: "lattice_query::cache",
                    count = keys_to_remove.len(),
                    "invalidate matching"
                );
            }

            for key in keys_to_remove {
                cache.remove(&key);
            }
        }
    }

    /// Invalidate all queries for a specific chain.
    ///
    /// Called on chain switch to clear stale chain-specific data.
    pub fn invalidate_chain(&self, chain_id: u64) {
        tracing::info!(target: "lattice_query::cache", chain_id, "invalidate chain");
        self.invalidate_matching(|key| key.chain_id() == Some(chain_id));
    }

    /// Invalidate all queries for a specific address.
    ///
    /// Called on account switch to clear stale address-specific data.
    pub fn invalidate_address(&self, address: Address) {
        tracing::info!(target: "lattice_query::cache", ?address, "invalidate address");
        self.invalidate_matching(|key| key.address() == Some(address));
    }

    /// Clear the entire cache.
    pub fn clear(&self) {
        if let Ok(mut cache) = self.cache.write() {
            let count = cache.len();
            cache.clear();
            tracing::info!(target: "lattice_query::cache", count, "cache cleared");
        }
    }

    /// Get the number of cached entries.
    pub fn len(&self) -> usize {
        self.cache.read().map(|c| c.len()).unwrap_or(0)
    }

    /// Check if the cache is empty.
    pub fn is_empty(&self) -> bool {
        self.cache.read().map(|c| c.is_empty()).unwrap_or(true)
    }

    /// Check if a request is already in flight for this key.
    pub fn is_fetching(&self, key: &QueryKey) -> bool {
        self.in_flight
            .read()
            .map(|f| f.contains_key(key))
            .unwrap_or(false)
    }

    /// Mark a request as in-flight.
    pub fn mark_fetching(&self, key: QueryKey) {
        if let Ok(mut in_flight) = self.in_flight.write() {
            let entry = in_flight.entry(key.clone()).or_default();
            entry.subscriber_count += 1;
            tracing::debug!(
                target: "lattice_query::cache",
                ?key,
                subscribers = entry.subscriber_count,
                "fetch started"
            );
        }
    }

    /// Mark a request as complete.
    pub fn mark_complete(&self, key: &QueryKey) {
        if let Ok(mut in_flight) = self.in_flight.write() {
            if let Some(state) = in_flight.get_mut(key) {
                state.subscriber_count = state.subscriber_count.saturating_sub(1);
                tracing::debug!(
                    target: "lattice_query::cache",
                    ?key,
                    remaining = state.subscriber_count,
                    "fetch complete"
                );
                if state.subscriber_count == 0 {
                    in_flight.remove(key);
                }
            }
        }
    }

    /// Complete an in-flight request with a result.
    ///
    /// If successful, caches the result. Always clears the in-flight state.
    pub fn complete_fetch<T: Clone + Send + Sync + 'static>(
        &self,
        key: &QueryKey,
        result: Result<T, QueryError>,
        options: &QueryOptions,
    ) {
        if let Ok(data) = result {
            self.set(key.clone(), data, options);
        }
        self.mark_complete(key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloy_primitives::address;

    #[test]
    fn test_cache_set_get() {
        let cache = QueryCache::new();
        let key = QueryKey::Balance {
            chain_id: 1,
            address: address!("d8dA6BF26964aF9D7eEd9e03E53415D37aA96045"),
        };

        cache.set(key.clone(), 1000u64, &QueryOptions::default());

        let entry = cache.get::<u64>(&key);
        assert!(entry.is_some());
        assert_eq!(entry.unwrap().data, 1000u64);
    }

    #[test]
    fn test_invalidate_chain() {
        let cache = QueryCache::new();
        let addr = address!("d8dA6BF26964aF9D7eEd9e03E53415D37aA96045");

        // Add entries for different chains
        cache.set(
            QueryKey::Balance {
                chain_id: 1,
                address: addr,
            },
            1000u64,
            &QueryOptions::default(),
        );
        cache.set(
            QueryKey::Balance {
                chain_id: 137,
                address: addr,
            },
            2000u64,
            &QueryOptions::default(),
        );

        assert_eq!(cache.len(), 2);

        // Invalidate chain 1
        cache.invalidate_chain(1);

        assert_eq!(cache.len(), 1);
        assert!(cache
            .get::<u64>(&QueryKey::Balance {
                chain_id: 1,
                address: addr
            })
            .is_none());
        assert!(cache
            .get::<u64>(&QueryKey::Balance {
                chain_id: 137,
                address: addr
            })
            .is_some());
    }

    #[test]
    fn test_in_flight_tracking() {
        let cache = QueryCache::new();
        let key = QueryKey::BlockNumber { chain_id: 1 };

        assert!(!cache.is_fetching(&key));

        cache.mark_fetching(key.clone());
        assert!(cache.is_fetching(&key));

        cache.mark_complete(&key);
        assert!(!cache.is_fetching(&key));
    }
}
