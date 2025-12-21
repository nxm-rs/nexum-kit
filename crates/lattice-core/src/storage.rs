//! Storage trait and implementations.

use serde::{de::DeserializeOwned, Serialize};
use std::fmt::Debug;

/// Storage keys for lattice state persistence.
pub mod storage_keys {
    /// Key for storing the last connected connector ID.
    pub const LAST_CONNECTOR: &str = "lastConnector";
    /// Key for storing recent connector IDs.
    pub const RECENT_CONNECTORS: &str = "recentConnectors";
    /// Key for storing transaction history.
    pub const TRANSACTIONS: &str = "transactions";
}

/// Abstract storage interface for persistence.
pub trait Storage: Debug {
    /// Get a value by key.
    fn get(&self, key: &str) -> Option<String>;

    /// Set a value by key.
    fn set(&self, key: &str, value: &str);

    /// Remove a value by key.
    fn remove(&self, key: &str);
}

/// Extension functions for Storage that handle JSON serialization.
pub trait StorageExt: Storage {
    /// Get and deserialize a JSON value.
    fn get_json<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        self.get(key)
            .and_then(|s| serde_json::from_str(&s).ok())
    }

    /// Serialize and set a JSON value.
    fn set_json<T: Serialize>(&self, key: &str, value: &T) {
        if let Ok(s) = serde_json::to_string(value) {
            self.set(key, &s);
        }
    }
}

// Blanket implementation for all Storage types
impl<T: Storage + ?Sized> StorageExt for T {}

/// LocalStorage implementation of the Storage trait.
///
/// Uses browser localStorage with a configurable prefix for keys.
#[derive(Debug, Clone)]
pub struct LocalStorage {
    prefix: String,
}

impl LocalStorage {
    /// Create a new LocalStorage with the given key prefix.
    pub fn new(prefix: impl Into<String>) -> Self {
        Self {
            prefix: prefix.into(),
        }
    }

    /// Get the full key with prefix.
    fn full_key(&self, key: &str) -> String {
        format!("{}.{}", self.prefix, key)
    }

    /// Get the browser's localStorage object.
    fn storage(&self) -> Option<web_sys::Storage> {
        web_sys::window()?.local_storage().ok()?
    }
}

impl Default for LocalStorage {
    fn default() -> Self {
        Self::new("lattice")
    }
}

impl Storage for LocalStorage {
    fn get(&self, key: &str) -> Option<String> {
        self.storage()?.get_item(&self.full_key(key)).ok()?
    }

    fn set(&self, key: &str, value: &str) {
        if let Some(storage) = self.storage() {
            let _ = storage.set_item(&self.full_key(key), value);
        }
    }

    fn remove(&self, key: &str) {
        if let Some(storage) = self.storage() {
            let _ = storage.remove_item(&self.full_key(key));
        }
    }
}
