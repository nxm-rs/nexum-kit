//! QueryCache implementation for caching async query results.

use std::any::Any;
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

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
/// Generic over the key type `K` which must implement `QueryKey`.
///
/// The cache is thread-safe (Send + Sync) for use across async boundaries.
///
/// # Example
///
/// ```rust
/// use lattice_query::{QueryCache, QueryOptions};
///
/// #[derive(Clone, Debug, PartialEq, Eq, Hash)]
/// enum MyKey {
///     User(u64),
///     Post(u64),
/// }
///
/// let cache: QueryCache<MyKey> = QueryCache::new();
/// cache.set(MyKey::User(1), "Alice".to_string(), &QueryOptions::default());
///
/// if let Some(entry) = cache.get::<String>(&MyKey::User(1)) {
///     println!("Got: {}", entry.data);
/// }
/// ```
#[derive(Clone)]
pub struct QueryCache<K: QueryKey> {
    /// The cache store (type-erased for flexibility).
    cache: Arc<RwLock<HashMap<K, CacheValue>>>,

    /// Track in-flight requests for deduplication.
    in_flight: Arc<RwLock<HashMap<K, InFlightState>>>,

    /// Default options for queries.
    default_options: QueryOptions,
}

/// State of an in-flight request.
#[derive(Clone, Debug, Default)]
struct InFlightState {
    /// Number of subscribers waiting for this request.
    subscriber_count: usize,
}

impl<K: QueryKey> Default for QueryCache<K> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: QueryKey> QueryCache<K> {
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
    pub fn get<T: Clone + Send + Sync + 'static>(&self, key: &K) -> Option<CacheEntry<T>> {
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
        key: K,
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
    pub fn contains(&self, key: &K) -> bool {
        self.cache
            .read()
            .map(|c| c.contains_key(key))
            .unwrap_or(false)
    }

    /// Invalidate a specific query.
    pub fn invalidate(&self, key: &K) {
        tracing::debug!(target: "lattice_query::cache", ?key, "invalidate");
        if let Ok(mut cache) = self.cache.write() {
            cache.remove(key);
        }
    }

    /// Invalidate queries matching a predicate.
    ///
    /// This is the primary method for bulk invalidation. Use it to implement
    /// domain-specific invalidation patterns.
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// // Invalidate all queries for a specific chain
    /// cache.invalidate_matching(|key| match key {
    ///     MyKey::Balance { chain_id, .. } => *chain_id == 1,
    ///     MyKey::BlockNumber { chain_id } => *chain_id == 1,
    ///     _ => false,
    /// });
    /// ```
    pub fn invalidate_matching<F>(&self, predicate: F)
    where
        F: Fn(&K) -> bool,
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
    pub fn is_fetching(&self, key: &K) -> bool {
        self.in_flight
            .read()
            .map(|f| f.contains_key(key))
            .unwrap_or(false)
    }

    /// Mark a request as in-flight.
    pub fn mark_fetching(&self, key: K) {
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
    pub fn mark_complete(&self, key: &K) {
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
        key: &K,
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

    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    enum TestKey {
        Balance { chain_id: u64, user: String },
        BlockNumber { chain_id: u64 },
    }

    #[test]
    fn test_cache_set_get() {
        let cache: QueryCache<TestKey> = QueryCache::new();
        let key = TestKey::Balance {
            chain_id: 1,
            user: "alice".to_string(),
        };

        cache.set(key.clone(), 1000u64, &QueryOptions::default());

        let entry = cache.get::<u64>(&key);
        assert!(entry.is_some());
        assert_eq!(entry.unwrap().data, 1000u64);
    }

    #[test]
    fn test_invalidate_matching() {
        let cache: QueryCache<TestKey> = QueryCache::new();

        // Add entries for different chains
        cache.set(
            TestKey::Balance {
                chain_id: 1,
                user: "alice".to_string(),
            },
            1000u64,
            &QueryOptions::default(),
        );
        cache.set(
            TestKey::Balance {
                chain_id: 137,
                user: "alice".to_string(),
            },
            2000u64,
            &QueryOptions::default(),
        );

        assert_eq!(cache.len(), 2);

        // Invalidate chain 1 using predicate
        cache.invalidate_matching(|key| match key {
            TestKey::Balance { chain_id, .. } => *chain_id == 1,
            TestKey::BlockNumber { chain_id } => *chain_id == 1,
        });

        assert_eq!(cache.len(), 1);
        assert!(cache
            .get::<u64>(&TestKey::Balance {
                chain_id: 1,
                user: "alice".to_string(),
            })
            .is_none());
        assert!(cache
            .get::<u64>(&TestKey::Balance {
                chain_id: 137,
                user: "alice".to_string(),
            })
            .is_some());
    }

    #[test]
    fn test_in_flight_tracking() {
        let cache: QueryCache<TestKey> = QueryCache::new();
        let key = TestKey::BlockNumber { chain_id: 1 };

        assert!(!cache.is_fetching(&key));

        cache.mark_fetching(key.clone());
        assert!(cache.is_fetching(&key));

        cache.mark_complete(&key);
        assert!(!cache.is_fetching(&key));
    }
}
