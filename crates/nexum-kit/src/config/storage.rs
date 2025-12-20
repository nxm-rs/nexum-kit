//! Pluggable storage abstraction
//!
//! Provides a trait for persisting data (last connector, recent wallets, etc.)
//! with a default localStorage implementation.

use serde::{de::DeserializeOwned, Serialize};
use std::fmt::Debug;

/// Storage abstraction for persisting data
///
/// Default implementation uses localStorage. Apps can provide custom
/// implementations for different storage backends.
///
/// Note: The generic JSON methods are provided as extension functions
/// rather than trait methods to keep the trait dyn-compatible.
pub trait Storage: Debug {
    /// Get a value by key
    fn get(&self, key: &str) -> Option<String>;

    /// Set a value by key
    fn set(&self, key: &str, value: &str);

    /// Remove a value by key
    fn remove(&self, key: &str);
}

/// Extension functions for Storage that handle JSON serialization
#[allow(dead_code)]
pub trait StorageExt: Storage {
    /// Get and deserialize a JSON value
    fn get_json<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        self.get(key)
            .and_then(|s| serde_json::from_str(&s).ok())
    }

    /// Serialize and set a JSON value
    fn set_json<T: Serialize>(&self, key: &str, value: &T) {
        if let Ok(s) = serde_json::to_string(value) {
            self.set(key, &s);
        }
    }
}

// Blanket implementation for all Storage types
impl<T: Storage + ?Sized> StorageExt for T {}

/// LocalStorage implementation of the Storage trait
///
/// Uses browser localStorage with a configurable prefix for keys.
#[derive(Debug, Clone)]
pub struct LocalStorage {
    prefix: String,
}

impl LocalStorage {
    /// Create a new LocalStorage with the given key prefix
    pub fn new(prefix: impl Into<String>) -> Self {
        Self {
            prefix: prefix.into(),
        }
    }

    /// Get the full key with prefix
    fn full_key(&self, key: &str) -> String {
        format!("{}.{}", self.prefix, key)
    }

    /// Get the browser's localStorage object
    fn storage(&self) -> Option<web_sys::Storage> {
        web_sys::window()?.local_storage().ok()?
    }
}

impl Default for LocalStorage {
    fn default() -> Self {
        Self::new("nk")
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

/// Storage keys used by NexumKit
pub mod keys {
    /// Key for storing the last used connector ID
    pub const LAST_CONNECTOR: &str = "lastConnector";

    /// Key for storing recent connector IDs
    pub const RECENT_CONNECTORS: &str = "recentConnectors";

    /// Key for storing transaction history
    pub const TRANSACTIONS: &str = "transactions";
}

#[cfg(test)]
mod tests {
    use super::*;

    // Mock storage for testing
    #[derive(Debug)]
    struct MockStorage {
        data: std::cell::RefCell<std::collections::HashMap<String, String>>,
    }

    impl MockStorage {
        fn new() -> Self {
            Self {
                data: std::cell::RefCell::new(std::collections::HashMap::new()),
            }
        }
    }

    impl Storage for MockStorage {
        fn get(&self, key: &str) -> Option<String> {
            self.data.borrow().get(key).cloned()
        }

        fn set(&self, key: &str, value: &str) {
            self.data.borrow_mut().insert(key.to_string(), value.to_string());
        }

        fn remove(&self, key: &str) {
            self.data.borrow_mut().remove(key);
        }
    }

    #[test]
    fn test_mock_storage() {
        let storage = MockStorage::new();
        storage.set("key", "value");
        assert_eq!(storage.get("key"), Some("value".to_string()));
        storage.remove("key");
        assert_eq!(storage.get("key"), None);
    }

    #[test]
    fn test_json_storage() {
        let storage = MockStorage::new();

        #[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
        struct TestData {
            name: String,
            value: i32,
        }

        let data = TestData {
            name: "test".to_string(),
            value: 42,
        };

        storage.set_json("data", &data);
        let retrieved: Option<TestData> = storage.get_json("data");
        assert_eq!(retrieved, Some(data));
    }
}
