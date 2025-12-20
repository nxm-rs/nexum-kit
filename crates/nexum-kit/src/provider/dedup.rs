//! WASM-compatible request deduplication provider layer with fan-out support.
//!
//! This layer deduplicates identical in-flight requests at the Provider level.
//! When multiple components request the same data simultaneously, only one RPC
//! call is made and all waiters receive the same response.
//!
//! Unlike the transport-level DeduplicationService, this works at the Provider
//! level and integrates with alloy's ProviderLayer pattern.

use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use alloy::network::Network;
use alloy::primitives::{keccak256, Address, Bytes, B256, U256, U64};
use alloy::providers::{Provider, ProviderCall, ProviderLayer, RootProvider};
use alloy::rpc::types::{Filter, Log};
use alloy::transports::{TransportErrorKind, TransportResult};
use serde::Serialize;

/// Cached response for fan-out.
/// We store successful responses as serialized JSON since TransportError is not Clone.
#[derive(Clone)]
enum CachedResult<T> {
    /// Successful response
    Success(T),
    /// Error message (TransportError doesn't implement Clone)
    Error(String),
}


/// State for an in-flight request with fan-out support.
struct InFlightRequest<T> {
    /// Shared result that will be populated when the request completes.
    result: Arc<RwLock<Option<CachedResult<T>>>>,
    /// Number of waiters (including the primary request).
    waiter_count: usize,
}

/// Tracks in-flight requests by hash key.
/// Uses serialized JSON as the cached value type for flexibility.
struct InFlightTracker {
    /// Map of request key hash to in-flight state (JSON string).
    requests: HashMap<B256, InFlightRequest<String>>,
}

impl Default for InFlightTracker {
    fn default() -> Self {
        Self {
            requests: HashMap::new(),
        }
    }
}

impl InFlightTracker {
    /// Check if a request is already in flight and get a handle to wait on it.
    fn get_waiter(&mut self, key: &B256) -> Option<Arc<RwLock<Option<CachedResult<String>>>>> {
        if let Some(request) = self.requests.get_mut(key) {
            request.waiter_count += 1;
            Some(request.result.clone())
        } else {
            None
        }
    }

    /// Mark a new request as in-flight and return the shared result handle.
    fn mark_in_flight(&mut self, key: B256) -> Arc<RwLock<Option<CachedResult<String>>>> {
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

    /// Set the result and decrement waiter count.
    fn complete(&mut self, key: &B256, result: &CachedResult<String>) {
        if let Some(request) = self.requests.get_mut(key) {
            // Set the result (only if not already set)
            if let Ok(mut guard) = request.result.write() {
                if guard.is_none() {
                    *guard = Some(result.clone());
                }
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
    P: Provider<N>,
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
    P: Provider<N>,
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

/// Yield execution to allow other tasks to run.
/// This is important in single-threaded WASM environments.
async fn yield_now() {
    use std::future::Future;
    use std::pin::Pin;
    use std::task::{Context, Poll};

    struct YieldNow {
        yielded: bool,
    }

    impl Future for YieldNow {
        type Output = ();

        fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
            if self.yielded {
                Poll::Ready(())
            } else {
                self.yielded = true;
                cx.waker().wake_by_ref();
                Poll::Pending
            }
        }
    }

    YieldNow { yielded: false }.await
}

/// Wait for a shared result to be populated.
async fn wait_for_result<T: serde::de::DeserializeOwned>(
    shared_result: Arc<RwLock<Option<CachedResult<String>>>>,
    in_flight: Arc<RwLock<InFlightTracker>>,
    key: B256,
) -> TransportResult<T> {
    loop {
        {
            let guard = shared_result.read().ok();
            if let Some(guard) = guard {
                if let Some(cached) = guard.as_ref() {
                    let cloned = cached.clone();
                    drop(guard);

                    // Release our waiter slot
                    if let Ok(mut tracker) = in_flight.write() {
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
        }

        // Yield to allow the primary request to make progress
        yield_now().await;
    }
}

#[cfg_attr(target_family = "wasm", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_family = "wasm"), async_trait::async_trait)]
impl<P, N> Provider<N> for DeduplicationProvider<P, N>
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
        let key = match params_hash("eth_getTransactionByHash", &(hash,)) {
            Ok(k) => k,
            Err(_) => return self.inner.get_transaction_by_hash(hash),
        };

        // Check if request is already in flight
        let existing_waiter = {
            let mut tracker = match self.in_flight.write() {
                Ok(t) => t,
                Err(_) => return self.inner.get_transaction_by_hash(hash),
            };
            tracker.get_waiter(&key)
        };

        if let Some(shared_result) = existing_waiter {
            // Secondary request - wait for the primary
            let in_flight = self.in_flight.clone();
            tracing::debug!(target: "nexum_kit::dedup", method = "eth_getTransactionByHash", "waiting for in-flight");

            return ProviderCall::BoxedFuture(Box::pin(async move {
                wait_for_result(shared_result, in_flight, key).await
            }));
        }

        // Primary request - mark as in-flight and make the call
        let _shared_result = {
            let mut tracker = match self.in_flight.write() {
                Ok(t) => t,
                Err(_) => return self.inner.get_transaction_by_hash(hash),
            };
            tracker.mark_in_flight(key)
        };

        let inner_call = self.inner.get_transaction_by_hash(hash);
        let in_flight = self.in_flight.clone();

        ProviderCall::BoxedFuture(Box::pin(async move {
            let result = inner_call.await;

            tracing::debug!(target: "nexum_kit::dedup", method = "eth_getTransactionByHash", "primary completed");

            // Store result for waiters
            let cached = match &result {
                Ok(value) => match serde_json::to_string(value) {
                    Ok(json) => CachedResult::Success(json),
                    Err(e) => CachedResult::Error(e.to_string()),
                },
                Err(e) => CachedResult::Error(e.to_string()),
            };

            if let Ok(mut tracker) = in_flight.write() {
                tracker.complete(&key, &cached);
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

        // Check if request is already in flight
        let existing_waiter = {
            let mut tracker = match self.in_flight.write() {
                Ok(t) => t,
                Err(_) => return self.inner.get_transaction_receipt(hash),
            };
            tracker.get_waiter(&key)
        };

        if let Some(shared_result) = existing_waiter {
            let in_flight = self.in_flight.clone();
            tracing::debug!(target: "nexum_kit::dedup", method = "eth_getTransactionReceipt", "waiting for in-flight");

            return ProviderCall::BoxedFuture(Box::pin(async move {
                wait_for_result(shared_result, in_flight, key).await
            }));
        }

        let _shared_result = {
            let mut tracker = match self.in_flight.write() {
                Ok(t) => t,
                Err(_) => return self.inner.get_transaction_receipt(hash),
            };
            tracker.mark_in_flight(key)
        };

        let inner_call = self.inner.get_transaction_receipt(hash);
        let in_flight = self.in_flight.clone();

        ProviderCall::BoxedFuture(Box::pin(async move {
            let result = inner_call.await;

            tracing::debug!(target: "nexum_kit::dedup", method = "eth_getTransactionReceipt", "primary completed");

            let cached = match &result {
                Ok(value) => match serde_json::to_string(value) {
                    Ok(json) => CachedResult::Success(json),
                    Err(e) => CachedResult::Error(e.to_string()),
                },
                Err(e) => CachedResult::Error(e.to_string()),
            };

            if let Ok(mut tracker) = in_flight.write() {
                tracker.complete(&key, &cached);
                tracker.release_waiter(&key);
            }

            result
        }))
    }

    async fn get_logs(&self, filter: &Filter) -> TransportResult<Vec<Log>> {
        let key = params_hash("eth_getLogs", filter)?;

        // Check if request is already in flight
        let existing_waiter = {
            let mut tracker = match self.in_flight.write() {
                Ok(t) => t,
                Err(_) => return self.inner.get_logs(filter).await,
            };
            tracker.get_waiter(&key)
        };

        if let Some(shared_result) = existing_waiter {
            tracing::debug!(target: "nexum_kit::dedup", method = "eth_getLogs", "waiting for in-flight");
            return wait_for_result(shared_result, self.in_flight.clone(), key).await;
        }

        let _shared_result = {
            let mut tracker = match self.in_flight.write() {
                Ok(t) => t,
                Err(_) => return self.inner.get_logs(filter).await,
            };
            tracker.mark_in_flight(key)
        };

        let result = self.inner.get_logs(filter).await;

        tracing::debug!(target: "nexum_kit::dedup", method = "eth_getLogs", "primary completed");

        let cached = match &result {
            Ok(value) => match serde_json::to_string(value) {
                Ok(json) => CachedResult::Success(json),
                Err(e) => CachedResult::Error(e.to_string()),
            },
            Err(e) => CachedResult::Error(e.to_string()),
        };

        if let Ok(mut tracker) = self.in_flight.write() {
            tracker.complete(&key, &cached);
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
    fn test_in_flight_tracker() {
        let mut tracker = InFlightTracker::default();
        let key = B256::ZERO;

        // No request in flight initially
        assert!(tracker.get_waiter(&key).is_none());

        // Mark as in-flight
        let result = tracker.mark_in_flight(key);
        assert!(result.read().unwrap().is_none());

        // Now should be able to get a waiter
        let waiter = tracker.get_waiter(&key);
        assert!(waiter.is_some());

        // Complete with a result
        tracker.complete(&key, &CachedResult::Success("test".to_string()));

        // Result should now be available
        let stored = result.read().unwrap();
        assert!(stored.is_some());
    }
}
