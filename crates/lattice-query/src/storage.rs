//! Cache storage backend trait.
//!
//! This module defines the `CacheStorage` trait that abstracts how cache
//! entries are stored. Implementations can provide in-memory, localStorage,
//! IndexedDB, or other storage backends.

use crate::entry::CacheEntry;
use crate::key::QueryKey;

/// Storage backend for cache entries.
///
/// Implement this trait to provide custom storage for the query cache.
/// The default implementation in lattice-leptos uses an in-memory HashMap.
///
/// # Example
///
/// ```rust,ignore
/// use lattice_query::{CacheStorage, CacheEntry, QueryKey};
///
/// struct MyStorage<K> {
///     // Your storage implementation
/// }
///
/// impl<K: QueryKey> CacheStorage<K> for MyStorage<K> {
///     fn get<T: Clone + 'static>(&self, key: &K) -> Option<CacheEntry<T>> {
///         // Retrieve from storage
///     }
///
///     fn set<T: Clone + Send + Sync + 'static>(&self, key: K, entry: CacheEntry<T>) {
///         // Store entry
///     }
///
///     // ... other methods
/// }
/// ```
pub trait CacheStorage<K: QueryKey>: Clone + Send + Sync + 'static {
    /// Retrieve a cached entry by key.
    ///
    /// Returns `None` if the key doesn't exist or the type doesn't match.
    fn get<T: Clone + 'static>(&self, key: &K) -> Option<CacheEntry<T>>;

    /// Store an entry in the cache.
    fn set<T: Clone + Send + Sync + 'static>(&self, key: K, entry: CacheEntry<T>);

    /// Remove an entry from the cache.
    fn remove(&self, key: &K);

    /// Check if a key exists in the cache.
    fn contains(&self, key: &K) -> bool;

    /// Clear all entries from the cache.
    fn clear(&self);

    /// Remove entries that don't match the predicate.
    ///
    /// Entries for which `predicate(key)` returns `false` are removed.
    fn retain<F>(&self, predicate: F)
    where
        F: Fn(&K) -> bool;

    /// Get the number of entries in the cache.
    fn len(&self) -> usize;

    /// Check if the cache is empty.
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
}
