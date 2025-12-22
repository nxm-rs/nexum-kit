//! Subscriber mechanism for deduplicated query requests.
//!
//! When multiple queries for the same key are in-flight, only one actually
//! fetches. The others subscribe to be notified when the fetch completes.

use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use crate::QueryKey;

/// Manages subscribers waiting for in-flight query results.
///
/// When multiple queries for the same key are deduplicated, subscribers
/// register to receive notification when the original fetch completes.
/// Subscribers then read the result from the shared cache.
pub struct FetchSubscribers<K: QueryKey> {
    /// Map from query key to list of callbacks to invoke on completion.
    /// Callbacks are FnOnce() - they don't receive data directly but instead
    /// read from the shared cache when notified.
    inner: Arc<RwLock<HashMap<K, Vec<Box<dyn FnOnce() + 'static>>>>>,
}

// SAFETY: WASM is single-threaded, so these are safe.
// The callbacks are only called from the same thread that created them.
unsafe impl<K: QueryKey> Send for FetchSubscribers<K> {}
unsafe impl<K: QueryKey> Sync for FetchSubscribers<K> {}

impl<K: QueryKey> Clone for FetchSubscribers<K> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

impl<K: QueryKey> Default for FetchSubscribers<K> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: QueryKey> FetchSubscribers<K> {
    /// Create a new empty subscribers collection.
    pub fn new() -> Self {
        Self {
            inner: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Register a callback to be invoked when a fetch for the given key completes.
    ///
    /// The callback receives no data - it should read from the shared cache
    /// to get the result. This avoids issues with type erasure and cloning.
    pub fn subscribe<F>(&self, key: K, callback: F)
    where
        F: FnOnce() + 'static,
    {
        if let Ok(mut map) = self.inner.write() {
            tracing::debug!(
                target: "lattice_leptos::subscribers",
                "subscriber registered for key"
            );
            map.entry(key).or_default().push(Box::new(callback));
        }
    }

    /// Notify all subscribers for a key that the fetch has completed.
    ///
    /// This removes all subscribers for the key and invokes their callbacks.
    /// Each callback should read from the cache to get the actual data.
    pub fn notify(&self, key: &K) {
        let callbacks = {
            if let Ok(mut map) = self.inner.write() {
                map.remove(key).unwrap_or_default()
            } else {
                return;
            }
        };

        let count = callbacks.len();
        if count > 0 {
            tracing::debug!(
                target: "lattice_leptos::subscribers",
                count,
                "notifying subscribers"
            );
        }

        for callback in callbacks {
            callback();
        }
    }

    /// Notify subscribers that a fetch failed (no data was cached).
    ///
    /// This is the same as notify() - subscribers will check the cache
    /// and find no data, handling the error case appropriately.
    pub fn notify_error(&self, key: &K) {
        self.notify(key);
    }

    /// Check if there are any subscribers waiting for a key.
    pub fn has_subscribers(&self, key: &K) -> bool {
        self.inner
            .read()
            .map(|map| map.get(key).map(|v| !v.is_empty()).unwrap_or(false))
            .unwrap_or(false)
    }

    /// Get the number of subscribers for a key.
    pub fn subscriber_count(&self, key: &K) -> usize {
        self.inner
            .read()
            .map(|map| map.get(key).map(|v| v.len()).unwrap_or(0))
            .unwrap_or(0)
    }
}
