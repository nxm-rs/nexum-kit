//! WASM-compatible request deduplication provider layer with fan-out support.
//!
//! This layer deduplicates identical in-flight requests at the Provider level.
//! When multiple components request the same data simultaneously, only one RPC
//! call is made and all waiters receive the same response.
//!
//! Uses [`async_lock::RwLock`] for async-safe locking that works on both WASM
//! and native targets.

use std::collections::HashMap;
use std::sync::Arc;

use alloy::network::Network;
use alloy::primitives::{keccak256, Address, Bytes, B256, U256, U64};
use alloy::providers::{Provider, ProviderCall, ProviderLayer, RootProvider};
use alloy::rpc::types::{Filter, Log};
use alloy::transports::{TransportErrorKind, TransportResult};
use async_lock::RwLock;
use serde::Serialize;

/// Cached response for fan-out.
/// We store successful responses as serialized JSON since TransportError is not Clone.
#[derive(Clone)]
enum CachedResult {
    /// Successful response (serialized JSON)
    Success(String),
    /// Error message (TransportError doesn't implement Clone)
    Error(String),
}

/// State for an in-flight request with fan-out support.
struct InFlightRequest {
    /// Shared result that will be populated when the request completes.
    result: Arc<RwLock<Option<CachedResult>>>,
    /// Number of waiters (including the primary request).
    waiter_count: usize,
}

/// Tracks in-flight requests by hash key.
#[derive(Default)]
struct InFlightTracker {
    /// Map of request key hash to in-flight state.
    requests: HashMap<B256, InFlightRequest>,
}

impl InFlightTracker {
    /// Check if a request is already in flight and get a handle to wait on it.
    fn get_waiter(&mut self, key: &B256) -> Option<Arc<RwLock<Option<CachedResult>>>> {
        if let Some(request) = self.requests.get_mut(key) {
            request.waiter_count += 1;
            Some(request.result.clone())
        } else {
            None
        }
    }

    /// Mark a new request as in-flight and return the shared result handle.
    fn mark_in_flight(&mut self, key: B256) -> Arc<RwLock<Option<CachedResult>>> {
        let result = Arc::new(RwLock::new(None));
        self.requests.insert(
            key,
            InFlightRequest {
                result: result.clone(),
                waiter_count: 1,
            },
        );
        result
    }

    /// Set the result for waiters.
    async fn complete(&mut self, key: &B256, result: CachedResult) {
        if let Some(request) = self.requests.get(key) {
            let mut guard = request.result.write().await;
            if guard.is_none() {
                *guard = Some(result);
            }
        }
    }

    /// Decrement waiter count and remove entry if no more waiters.
    fn release_waiter(&mut self, key: &B256) {
        if let Some(request) = self.requests.get_mut(key) {
            request.waiter_count = request.waiter_count.saturating_sub(1);
            if request.waiter_count == 0 {
                self.requests.remove(key);
            }
        }
    }
}

/// Compute a hash key from method and params.
fn params_hash<P: Serialize>(method: &str, params: &P) -> TransportResult<B256> {
    let params_json = serde_json::to_string(params).map_err(TransportErrorKind::custom)?;
    let mut data = method.as_bytes().to_vec();
    data.extend_from_slice(params_json.as_bytes());
    Ok(keccak256(&data))
}

/// WASM-compatible deduplication layer with fan-out support.
///
/// This layer deduplicates identical in-flight RPC requests. When multiple
/// callers request the same data simultaneously, only one RPC call is made
/// and all callers receive the same response through a fan-out mechanism.
///
/// # How It Works
///
/// 1. First request for a key starts the actual RPC call
/// 2. Subsequent requests for the same key wait on a shared result
/// 3. When the RPC completes, all waiters receive the response
/// 4. The entry is cleaned up when all waiters have received the result
#[derive(Clone)]
pub struct DeduplicationProviderLayer {
    in_flight: Arc<RwLock<InFlightTracker>>,
}

impl DeduplicationProviderLayer {
    /// Create a new deduplication layer.
    pub fn new() -> Self {
        Self {
            in_flight: Arc::new(RwLock::new(InFlightTracker::default())),
        }
    }
}

impl Default for DeduplicationProviderLayer {
    fn default() -> Self {
        Self::new()
    }
}

impl<P, N> ProviderLayer<P, N> for DeduplicationProviderLayer
where
    P: Provider<N> + Clone + 'static,
    N: Network,
{
    type Provider = DeduplicationProvider<P, N>;

    fn layer(&self, inner: P) -> Self::Provider {
        DeduplicationProvider::new(inner, self.in_flight.clone())
    }
}

/// Provider wrapper that adds deduplication with fan-out.
#[derive(Clone)]
pub struct DeduplicationProvider<P, N> {
    inner: P,
    in_flight: Arc<RwLock<InFlightTracker>>,
    _network: std::marker::PhantomData<N>,
}

impl<P, N> DeduplicationProvider<P, N>
where
    P: Provider<N> + Clone + 'static,
    N: Network,
{
    /// Create a new deduplication provider.
    fn new(inner: P, in_flight: Arc<RwLock<InFlightTracker>>) -> Self {
        Self {
            inner,
            in_flight,
            _network: std::marker::PhantomData,
        }
    }
}

/// Runtime-agnostic yield that works on both WASM and native.
async fn yield_now() {
    use std::future::Future;
    use std::pin::Pin;
    use std::task::{Context, Poll};

    struct YieldNow(bool);

    impl Future for YieldNow {
        type Output = ();
        fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
            if self.0 {
                Poll::Ready(())
            } else {
                self.0 = true;
                cx.waker().wake_by_ref();
                Poll::Pending
            }
        }
    }

    YieldNow(false).await
}

/// Wait for a shared result to be populated.
async fn wait_for_result<T: serde::de::DeserializeOwned>(
    shared_result: Arc<RwLock<Option<CachedResult>>>,
    in_flight: Arc<RwLock<InFlightTracker>>,
    key: B256,
) -> TransportResult<T> {
    loop {
        {
            let guard = shared_result.read().await;
            if let Some(cached) = guard.as_ref() {
                let cloned = cached.clone();
                drop(guard);

                // Release our waiter slot
                {
                    let mut tracker = in_flight.write().await;
                    tracker.release_waiter(&key);
                }

                // Deserialize the result
                return match cloned {
                    CachedResult::Success(json) => {
                        serde_json::from_str(&json).map_err(TransportErrorKind::custom)
                    }
                    CachedResult::Error(msg) => Err(TransportErrorKind::custom_str(&msg)),
                };
            }
        }

        // Yield to allow the primary request to make progress
        yield_now().await;
    }
}

#[cfg_attr(target_family = "wasm", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_family = "wasm"), async_trait::async_trait)]
impl<P, N> Provider<N> for DeduplicationProvider<P, N>
where
    P: Provider<N> + Clone + 'static,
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
        let key = match params_hash("eth_getTransactionByHash", &(hash,)) {
            Ok(k) => k,
            Err(_) => return self.inner.get_transaction_by_hash(hash),
        };

        let in_flight = self.in_flight.clone();
        let inner = self.inner.clone();

        ProviderCall::BoxedFuture(Box::pin(async move {
            // Check if request is already in flight
            let waiter = {
                let mut tracker = in_flight.write().await;
                tracker.get_waiter(&key)
            };

            if let Some(shared_result) = waiter {
                tracing::debug!(target: "lattice_core::dedup", method = "eth_getTransactionByHash", "waiting for in-flight");
                return wait_for_result(shared_result, in_flight, key).await;
            }

            // Mark as in-flight
            {
                let mut tracker = in_flight.write().await;
                tracker.mark_in_flight(key);
            }

            // Make the actual request
            let result = inner.get_transaction_by_hash(hash).await;

            tracing::debug!(target: "lattice_core::dedup", method = "eth_getTransactionByHash", "primary completed");

            // Store result for waiters
            let cached = match &result {
                Ok(value) => match serde_json::to_string(value) {
                    Ok(json) => CachedResult::Success(json),
                    Err(e) => CachedResult::Error(e.to_string()),
                },
                Err(e) => CachedResult::Error(e.to_string()),
            };

            {
                let mut tracker = in_flight.write().await;
                tracker.complete(&key, cached).await;
                tracker.release_waiter(&key);
            }

            result
        }))
    }

    fn get_transaction_receipt(
        &self,
        hash: alloy::primitives::TxHash,
    ) -> ProviderCall<(alloy::primitives::TxHash,), Option<N::ReceiptResponse>> {
        let key = match params_hash("eth_getTransactionReceipt", &(hash,)) {
            Ok(k) => k,
            Err(_) => return self.inner.get_transaction_receipt(hash),
        };

        let in_flight = self.in_flight.clone();
        let inner = self.inner.clone();

        ProviderCall::BoxedFuture(Box::pin(async move {
            // Check if request is already in flight
            let waiter = {
                let mut tracker = in_flight.write().await;
                tracker.get_waiter(&key)
            };

            if let Some(shared_result) = waiter {
                tracing::debug!(target: "lattice_core::dedup", method = "eth_getTransactionReceipt", "waiting for in-flight");
                return wait_for_result(shared_result, in_flight, key).await;
            }

            // Mark as in-flight
            {
                let mut tracker = in_flight.write().await;
                tracker.mark_in_flight(key);
            }

            // Make the actual request
            let result = inner.get_transaction_receipt(hash).await;

            tracing::debug!(target: "lattice_core::dedup", method = "eth_getTransactionReceipt", "primary completed");

            // Store result for waiters
            let cached = match &result {
                Ok(value) => match serde_json::to_string(value) {
                    Ok(json) => CachedResult::Success(json),
                    Err(e) => CachedResult::Error(e.to_string()),
                },
                Err(e) => CachedResult::Error(e.to_string()),
            };

            {
                let mut tracker = in_flight.write().await;
                tracker.complete(&key, cached).await;
                tracker.release_waiter(&key);
            }

            result
        }))
    }

    async fn get_logs(&self, filter: &Filter) -> TransportResult<Vec<Log>> {
        let key = params_hash("eth_getLogs", filter)?;

        // Check if request is already in flight
        let waiter = {
            let mut tracker = self.in_flight.write().await;
            tracker.get_waiter(&key)
        };

        if let Some(shared_result) = waiter {
            tracing::debug!(target: "lattice_core::dedup", method = "eth_getLogs", "waiting for in-flight");
            return wait_for_result(shared_result, self.in_flight.clone(), key).await;
        }

        // Mark as in-flight
        {
            let mut tracker = self.in_flight.write().await;
            tracker.mark_in_flight(key);
        }

        // Make the actual request
        let result = self.inner.get_logs(filter).await;

        tracing::debug!(target: "lattice_core::dedup", method = "eth_getLogs", "primary completed");

        // Store result for waiters
        let cached = match &result {
            Ok(value) => match serde_json::to_string(value) {
                Ok(json) => CachedResult::Success(json),
                Err(e) => CachedResult::Error(e.to_string()),
            },
            Err(e) => CachedResult::Error(e.to_string()),
        };

        {
            let mut tracker = self.in_flight.write().await;
            tracker.complete(&key, cached).await;
            tracker.release_waiter(&key);
        }

        result
    }

    // Delegate methods that shouldn't be deduplicated (state-changing or time-sensitive)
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
    fn test_params_hash() {
        let hash1 = params_hash("eth_getBalance", &("0x123",)).unwrap();
        let hash2 = params_hash("eth_getBalance", &("0x456",)).unwrap();
        let hash3 = params_hash("eth_getBalance", &("0x123",)).unwrap();

        assert_ne!(hash1, hash2);
        assert_eq!(hash1, hash3);
    }

    #[test]
    fn test_in_flight_tracker_sync() {
        let mut tracker = InFlightTracker::default();
        let key = B256::ZERO;

        // No request in flight initially
        assert!(tracker.get_waiter(&key).is_none());

        // Mark as in-flight
        let _result = tracker.mark_in_flight(key);

        // Now should be able to get a waiter
        let waiter = tracker.get_waiter(&key);
        assert!(waiter.is_some());

        // Release waiter
        tracker.release_waiter(&key);
        tracker.release_waiter(&key); // Release initial + waiter

        // Should be cleaned up
        assert!(tracker.get_waiter(&key).is_none());
    }
}
