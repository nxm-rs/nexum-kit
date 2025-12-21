//! In-memory cache storage implementation.

use std::any::Any;
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use crate::entry::CacheEntry;
use crate::key::QueryKey;
use crate::storage::CacheStorage;

/// Thread-safe cache entry wrapper.
type CacheValue = Box<dyn Any + Send + Sync>;

/// In-memory cache storage using `HashMap`.
///
/// This is the default storage backend, suitable for most use cases.
/// Data is stored in memory and lost on page refresh.
///
/// # Example
///
/// ```rust
/// use lattice_query::{MemoryStorage, CacheStorage, CacheEntry, QueryOptions};
///
/// #[derive(Clone, Debug, PartialEq, Eq, Hash)]
/// enum MyKey { User(u64) }
///
/// let storage: MemoryStorage<MyKey> = MemoryStorage::new();
/// let entry = CacheEntry::new("Alice".to_string(), &QueryOptions::default());
/// storage.set(MyKey::User(1), entry);
/// ```
#[derive(Clone)]
pub struct MemoryStorage<K: QueryKey> {
    cache: Arc<RwLock<HashMap<K, CacheValue>>>,
}

impl<K: QueryKey> Default for MemoryStorage<K> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: QueryKey> MemoryStorage<K> {
    /// Create a new empty memory storage.
    pub fn new() -> Self {
        Self {
            cache: Arc::new(RwLock::new(HashMap::new())),
        }
    }
}

impl<K: QueryKey> CacheStorage<K> for MemoryStorage<K> {
    fn get<T: Clone + 'static>(&self, key: &K) -> Option<CacheEntry<T>> {
        let cache = self.cache.read().ok()?;
        cache
            .get(key)
            .and_then(|entry| entry.downcast_ref::<CacheEntry<T>>())
            .cloned()
    }

    fn set<T: Clone + Send + Sync + 'static>(&self, key: K, entry: CacheEntry<T>) {
        if let Ok(mut cache) = self.cache.write() {
            cache.insert(key, Box::new(entry) as CacheValue);
        }
    }

    fn remove(&self, key: &K) {
        if let Ok(mut cache) = self.cache.write() {
            cache.remove(key);
        }
    }

    fn contains(&self, key: &K) -> bool {
        self.cache
            .read()
            .map(|c| c.contains_key(key))
            .unwrap_or(false)
    }

    fn clear(&self) {
        if let Ok(mut cache) = self.cache.write() {
            cache.clear();
        }
    }

    fn retain<F>(&self, predicate: F)
    where
        F: Fn(&K) -> bool,
    {
        if let Ok(mut cache) = self.cache.write() {
            cache.retain(|k, _| predicate(k));
        }
    }

    fn len(&self) -> usize {
        self.cache.read().map(|c| c.len()).unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::options::QueryOptions;

    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    enum TestKey {
        User(u64),
    }

    #[test]
    fn test_memory_storage_set_get() {
        let storage: MemoryStorage<TestKey> = MemoryStorage::new();
        let entry = CacheEntry::new("Alice".to_string(), &QueryOptions::default());

        storage.set(TestKey::User(1), entry);

        let retrieved = storage.get::<String>(&TestKey::User(1));
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().data, "Alice");
    }

    #[test]
    fn test_memory_storage_remove() {
        let storage: MemoryStorage<TestKey> = MemoryStorage::new();
        let entry = CacheEntry::new("Alice".to_string(), &QueryOptions::default());

        storage.set(TestKey::User(1), entry);
        assert!(storage.contains(&TestKey::User(1)));

        storage.remove(&TestKey::User(1));
        assert!(!storage.contains(&TestKey::User(1)));
    }

    #[test]
    fn test_memory_storage_retain() {
        let storage: MemoryStorage<TestKey> = MemoryStorage::new();

        storage.set(TestKey::User(1), CacheEntry::new("Alice", &QueryOptions::default()));
        storage.set(TestKey::User(2), CacheEntry::new("Bob", &QueryOptions::default()));
        storage.set(TestKey::User(3), CacheEntry::new("Charlie", &QueryOptions::default()));

        assert_eq!(storage.len(), 3);

        // Keep only user 2
        storage.retain(|k| matches!(k, TestKey::User(2)));

        assert_eq!(storage.len(), 1);
        assert!(storage.contains(&TestKey::User(2)));
        assert!(!storage.contains(&TestKey::User(1)));
    }
}
