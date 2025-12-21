//! WASM-compatible RPC cache provider layer.
//!
//! This layer caches RPC responses at the Provider level for methods that
//! return immutable data (transactions, receipts, blocks by hash).

use std::collections::HashMap;
use std::num::NonZeroUsize;
use std::sync::{Arc, RwLock};

use alloy::network::Network;
use alloy::primitives::{keccak256, Address, Bytes, B256, U256, U64};
use alloy::providers::{Provider, ProviderCall, ProviderLayer, RootProvider};
use alloy::rpc::types::{Filter, Log};
use alloy::transports::{TransportErrorKind, TransportResult};
use serde::{de::DeserializeOwned, Serialize};
use web_time::Instant;

/// Simple LRU cache implementation for WASM compatibility.
struct LruCache<V> {
    capacity: NonZeroUsize,
    entries: HashMap<B256, V>,
    order: Vec<B256>,
}

impl<V> LruCache<V> {
    fn new(capacity: NonZeroUsize) -> Self {
        Self {
            capacity,
            entries: HashMap::with_capacity(capacity.get()),
            order: Vec::with_capacity(capacity.get()),
        }
    }

    fn get(&mut self, key: &B256) -> Option<&V> {
        if self.entries.contains_key(key) {
            self.order.retain(|k| k != key);
            self.order.push(*key);
            self.entries.get(key)
        } else {
            None
        }
    }

    fn insert(&mut self, key: B256, value: V) {
        if self.entries.contains_key(&key) {
            self.entries.insert(key, value);
            self.order.retain(|k| k != &key);
            self.order.push(key);
        } else {
            if self.entries.len() >= self.capacity.get() {
                if let Some(old_key) = self.order.first().cloned() {
                    self.entries.remove(&old_key);
                    self.order.remove(0);
                }
            }
            self.entries.insert(key, value);
            self.order.push(key);
        }
    }
}

/// Cached entry with serialized JSON data.
#[derive(Clone)]
struct CacheEntry {
    /// Serialized JSON response.
    json: String,
    /// When this entry was cached.
    #[allow(dead_code)]
    cached_at: Instant,
}

/// Shared cache for RPC responses.
#[derive(Clone)]
pub struct SharedCache {
    cache: Arc<RwLock<LruCache<CacheEntry>>>,
    max_items: u32,
}

impl SharedCache {
    /// Create a new shared cache with the given capacity.
    pub fn new(max_items: u32) -> Self {
        let capacity = NonZeroUsize::new(max_items as usize).unwrap_or(NonZeroUsize::new(1000).unwrap());
        Self {
            cache: Arc::new(RwLock::new(LruCache::new(capacity))),
            max_items,
        }
    }

    /// Get a deserialized value from the cache.
    pub fn get_deserialized<T: DeserializeOwned>(&self, key: &B256) -> TransportResult<Option<T>> {
        let mut cache = self.cache.write().map_err(|_| {
            TransportErrorKind::custom_str("Cache lock poisoned")
        })?;

        if let Some(entry) = cache.get(key) {
            let value: T = serde_json::from_str(&entry.json)
                .map_err(TransportErrorKind::custom)?;
            Ok(Some(value))
        } else {
            Ok(None)
        }
    }

    /// Store a serialized value in the cache.
    pub fn put<T: Serialize>(&self, key: B256, value: &T) -> TransportResult<()> {
        let json = serde_json::to_string(value).map_err(TransportErrorKind::custom)?;

        let mut cache = self.cache.write().map_err(|_| {
            TransportErrorKind::custom_str("Cache lock poisoned")
        })?;

        cache.insert(key, CacheEntry {
            json,
            cached_at: Instant::now(),
        });

        Ok(())
    }

    /// Returns the maximum number of items.
    pub const fn max_items(&self) -> u32 {
        self.max_items
    }
}

/// Compute a hash key from method and params.
fn params_hash<P: Serialize>(method: &str, params: &P) -> TransportResult<B256> {
    let params_json = serde_json::to_string(params).map_err(TransportErrorKind::custom)?;
    let mut data = method.as_bytes().to_vec();
    data.extend_from_slice(params_json.as_bytes());
    Ok(keccak256(&data))
}

/// WASM-compatible RPC cache layer.
///
/// This layer caches immutable RPC responses (transactions by hash, receipts, etc.).
/// It does NOT cache queries with block tags like "latest" or "pending".
#[derive(Clone)]
pub struct CacheLayer {
    cache: SharedCache,
}

impl CacheLayer {
    /// Create a new cache layer with the given capacity.
    pub fn new(max_items: u32) -> Self {
        Self {
            cache: SharedCache::new(max_items),
        }
    }

    /// Returns the shared cache.
    pub fn cache(&self) -> SharedCache {
        self.cache.clone()
    }
}

impl<P, N> ProviderLayer<P, N> for CacheLayer
where
    P: Provider<N>,
    N: Network,
{
    type Provider = CacheProvider<P, N>;

    fn layer(&self, inner: P) -> Self::Provider {
        CacheProvider::new(inner, self.cache())
    }
}

/// Provider wrapper that adds caching functionality.
#[derive(Clone)]
pub struct CacheProvider<P, N> {
    inner: P,
    cache: SharedCache,
    _network: std::marker::PhantomData<N>,
}

impl<P, N> CacheProvider<P, N>
where
    P: Provider<N>,
    N: Network,
{
    /// Create a new cache provider.
    pub fn new(inner: P, cache: SharedCache) -> Self {
        Self {
            inner,
            cache,
            _network: std::marker::PhantomData,
        }
    }
}

#[cfg_attr(target_family = "wasm", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_family = "wasm"), async_trait::async_trait)]
impl<P, N> Provider<N> for CacheProvider<P, N>
where
    P: Provider<N>,
    N: Network,
{
    #[inline(always)]
    fn root(&self) -> &RootProvider<N> {
        self.inner.root()
    }

    fn get_transaction_by_hash(
        &self,
        hash: alloy::primitives::TxHash,
    ) -> ProviderCall<(alloy::primitives::TxHash,), Option<N::TransactionResponse>> {
        let cache_key = params_hash("eth_getTransactionByHash", &(hash,)).ok();

        // Check cache first
        if let Some(key) = cache_key {
            if let Ok(Some(cached)) = self.cache.get_deserialized(&key) {
                return ProviderCall::BoxedFuture(Box::pin(async move { Ok(cached) }));
            }
        }

        // Cache miss - make the request
        let inner_call = self.inner.get_transaction_by_hash(hash);
        let cache = self.cache.clone();

        ProviderCall::BoxedFuture(Box::pin(async move {
            let result = inner_call.await?;

            // Cache the result
            if let Some(ref tx) = result {
                if let Ok(key) = params_hash("eth_getTransactionByHash", &(hash,)) {
                    let _ = cache.put(key, tx);
                }
            }

            Ok(result)
        }))
    }

    fn get_transaction_receipt(
        &self,
        hash: alloy::primitives::TxHash,
    ) -> ProviderCall<(alloy::primitives::TxHash,), Option<N::ReceiptResponse>> {
        let cache_key = params_hash("eth_getTransactionReceipt", &(hash,)).ok();

        if let Some(key) = cache_key {
            if let Ok(Some(cached)) = self.cache.get_deserialized(&key) {
                return ProviderCall::BoxedFuture(Box::pin(async move { Ok(cached) }));
            }
        }

        let inner_call = self.inner.get_transaction_receipt(hash);
        let cache = self.cache.clone();

        ProviderCall::BoxedFuture(Box::pin(async move {
            let result = inner_call.await?;

            if let Some(ref receipt) = result {
                if let Ok(key) = params_hash("eth_getTransactionReceipt", &(hash,)) {
                    let _ = cache.put(key, receipt);
                }
            }

            Ok(result)
        }))
    }

    async fn get_logs(&self, filter: &Filter) -> TransportResult<Vec<Log>> {
        // Only cache if filter has specific block hash (immutable)
        let is_cacheable = filter.block_option.as_block_hash().is_some();

        if !is_cacheable {
            return self.inner.get_logs(filter).await;
        }

        let cache_key = params_hash("eth_getLogs", filter).ok();

        if let Some(key) = cache_key {
            if let Ok(Some(cached)) = self.cache.get_deserialized::<Vec<Log>>(&key) {
                return Ok(cached);
            }
        }

        let result = self.inner.get_logs(filter).await?;

        if let Ok(key) = params_hash("eth_getLogs", filter) {
            let _ = self.cache.put(key, &result);
        }

        Ok(result)
    }

    // Delegate all other methods to inner provider
    fn get_balance(&self, address: Address) -> alloy::providers::RpcWithBlock<Address, U256> {
        self.inner.get_balance(address)
    }

    fn get_code_at(&self, address: Address) -> alloy::providers::RpcWithBlock<Address, Bytes> {
        self.inner.get_code_at(address)
    }

    fn get_transaction_count(&self, address: Address) -> alloy::providers::RpcWithBlock<Address, U64, u64, fn(U64) -> u64> {
        self.inner.get_transaction_count(address)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_shared_cache() {
        let cache = SharedCache::new(10);
        let key = B256::ZERO;

        // Initially empty
        let result: TransportResult<Option<String>> = cache.get_deserialized(&key);
        assert!(result.unwrap().is_none());

        // Store a value
        cache.put(key, &"test_value".to_string()).unwrap();

        // Should be retrievable
        let result: TransportResult<Option<String>> = cache.get_deserialized(&key);
        assert_eq!(result.unwrap(), Some("test_value".to_string()));
    }

    #[test]
    fn test_lru_eviction() {
        let cache = SharedCache::new(2);

        let key1 = B256::repeat_byte(1);
        let key2 = B256::repeat_byte(2);
        let key3 = B256::repeat_byte(3);

        cache.put(key1, &"value1".to_string()).unwrap();
        cache.put(key2, &"value2".to_string()).unwrap();

        // Access key1 to make it most recently used
        let _: Option<String> = cache.get_deserialized(&key1).unwrap();

        // Insert key3, should evict key2 (least recently used)
        cache.put(key3, &"value3".to_string()).unwrap();

        assert!(cache.get_deserialized::<String>(&key1).unwrap().is_some());
        assert!(cache.get_deserialized::<String>(&key2).unwrap().is_none());
        assert!(cache.get_deserialized::<String>(&key3).unwrap().is_some());
    }
}
