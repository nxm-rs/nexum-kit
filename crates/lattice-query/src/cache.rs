//! QueryCache implementation for caching async query results.

use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use crate::entry::CacheEntry;
use crate::error::QueryError;
use crate::key::QueryKey;
use crate::memory::MemoryStorage;
use crate::options::QueryOptions;
use crate::storage::CacheStorage;

/// State of an in-flight request.
#[derive(Clone, Debug, Default)]
struct InFlightState {
    /// Number of subscribers waiting for this request.
    subscriber_count: usize,
}

/// Central query cache manager.
///
/// Manages all cached queries with stale-while-revalidate semantics.
/// Generic over:
/// - `K`: The query key type (must implement `QueryKey`)
/// - `S`: The storage backend (must implement `CacheStorage<K>`)
///
/// The cache handles request deduplication via in-flight tracking,
/// while the actual data storage is delegated to the storage backend.
///
/// # Example
///
/// ```rust
/// use lattice_query::{QueryCache, QueryOptions, MemoryStorage};
///
/// #[derive(Clone, Debug, PartialEq, Eq, Hash)]
/// enum MyKey {
///     User(u64),
///     Post(u64),
/// }
///
/// // Default: uses MemoryStorage
/// let cache: QueryCache<MyKey> = QueryCache::new();
/// cache.set(MyKey::User(1), "Alice".to_string(), &QueryOptions::default());
///
/// if let Some(entry) = cache.get::<String>(&MyKey::User(1)) {
///     println!("Got: {}", entry.data);
/// }
/// ```
#[derive(Clone)]
pub struct QueryCache<K: QueryKey, S: CacheStorage<K> = MemoryStorage<K>> {
    /// The storage backend.
    storage: S,

    /// Track in-flight requests for deduplication.
    in_flight: Arc<RwLock<HashMap<K, InFlightState>>>,

    /// Default options for queries.
    default_options: QueryOptions,
}

impl<K: QueryKey> Default for QueryCache<K, MemoryStorage<K>> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: QueryKey> QueryCache<K, MemoryStorage<K>> {
    /// Create a new QueryCache with in-memory storage.
    pub fn new() -> Self {
        Self::with_storage(MemoryStorage::new())
    }

    /// Create a new QueryCache with custom default options.
    pub fn with_options(options: QueryOptions) -> Self {
        Self {
            storage: MemoryStorage::new(),
            in_flight: Arc::new(RwLock::new(HashMap::new())),
            default_options: options,
        }
    }
}

impl<K: QueryKey, S: CacheStorage<K>> QueryCache<K, S> {
    /// Create a new QueryCache with a custom storage backend.
    pub fn with_storage(storage: S) -> Self {
        Self {
            storage,
            in_flight: Arc::new(RwLock::new(HashMap::new())),
            default_options: QueryOptions::default(),
        }
    }

    /// Create a new QueryCache with custom storage and options.
    pub fn with_storage_and_options(storage: S, options: QueryOptions) -> Self {
        Self {
            storage,
            in_flight: Arc::new(RwLock::new(HashMap::new())),
            default_options: options,
        }
    }

    /// Get the storage backend.
    pub fn storage(&self) -> &S {
        &self.storage
    }

    /// Get the default options.
    pub fn default_options(&self) -> &QueryOptions {
        &self.default_options
    }

    /// Get cached data if available and not expired.
    pub fn get<T: Clone + Send + Sync + 'static>(&self, key: &K) -> Option<CacheEntry<T>> {
        let entry = self.storage.get::<T>(key)?;

        if entry.is_expired() {
            tracing::debug!(target: "lattice_query::cache", ?key, "cache expired");
            self.storage.remove(key);
            return None;
        }

        let stale = entry.is_stale();
        tracing::debug!(target: "lattice_query::cache", ?key, stale, "cache hit");
        Some(entry)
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
        self.storage.set(key, entry);
    }

    /// Check if a key exists in the cache (even if expired).
    pub fn contains(&self, key: &K) -> bool {
        self.storage.contains(key)
    }

    /// Invalidate a specific query.
    pub fn invalidate(&self, key: &K) {
        tracing::debug!(target: "lattice_query::cache", ?key, "invalidate");
        self.storage.remove(key);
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
        let len_before = self.storage.len();
        // Keep entries that DON'T match the predicate
        self.storage.retain(|k| !predicate(k));
        let removed = len_before - self.storage.len();

        if removed > 0 {
            tracing::debug!(
                target: "lattice_query::cache",
                count = removed,
                "invalidate matching"
            );
        }
    }

    /// Clear the entire cache.
    pub fn clear(&self) {
        let count = self.storage.len();
        self.storage.clear();
        tracing::info!(target: "lattice_query::cache", count, "cache cleared");
    }

    /// Get the number of cached entries.
    pub fn len(&self) -> usize {
        self.storage.len()
    }

    /// Check if the cache is empty.
    pub fn is_empty(&self) -> bool {
        self.storage.is_empty()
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
