//! Contract read queries.

use std::hash::{Hash, Hasher};
use std::collections::hash_map::DefaultHasher;

use alloy::primitives::{address, Address, Bytes};
use alloy::rpc::types::TransactionRequest;
use alloy::sol_types::SolCall;
use lattice_query::{QueryError, QueryOptions};

use crate::{EthQueryKey, Provider};
use super::EthQuery;

/// Multicall3 contract address (deployed on most chains).
pub const MULTICALL3_ADDRESS: Address = address!("cA11bde05977b3631167028862bE2a173976CA11");

/// Arguments for a typed contract read.
#[derive(Clone, Debug)]
pub struct ContractCallArgs<T: SolCall> {
    pub address: Address,
    pub call: T,
}

/// Query for reading from a contract with typed ABI.
#[derive(Clone, Copy, Debug, Default)]
pub struct ReadContractQuery<T: SolCall>(std::marker::PhantomData<T>);

impl<T: SolCall> ReadContractQuery<T> {
    pub fn new() -> Self {
        Self(std::marker::PhantomData)
    }
}

#[cfg_attr(target_family = "wasm", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_family = "wasm"), async_trait::async_trait)]
impl<T> EthQuery for ReadContractQuery<T>
where
    T: SolCall + Clone + Send + Sync + 'static,
    T::Return: Clone + Send + Sync + 'static,
{
    type Output = T::Return;
    type Args = ContractCallArgs<T>;

    fn key(&self, args: &Self::Args, chain_id: u64) -> EthQueryKey {
        let data = Bytes::from(args.call.abi_encode());
        EthQueryKey::ReadContract {
            chain_id,
            address: args.address,
            data,
        }
    }

    async fn fetch<P>(
        &self,
        args: Self::Args,
        provider: P,
    ) -> Result<Self::Output, QueryError>
    where
        P: Provider + Clone + Send + Sync + 'static,
    {
        let data = Bytes::from(args.call.abi_encode());
        let tx = TransactionRequest::default()
            .to(args.address)
            .input(data.into());

        let result = provider
            .call(tx)
            .await
            .map_err(|e| QueryError::Rpc(e.to_string()))?;

        T::abi_decode_returns(&result)
            .map_err(|e| QueryError::Decode(e.to_string()))
    }

    fn options(&self) -> QueryOptions {
        QueryOptions::default()
    }
}

/// Arguments for a raw contract read.
#[derive(Clone, Debug)]
pub struct RawContractCallArgs {
    pub address: Address,
    pub data: Bytes,
}

/// Query for reading from a contract with raw bytes.
#[derive(Clone, Copy, Debug, Default)]
pub struct ReadContractRawQuery;

#[cfg_attr(target_family = "wasm", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_family = "wasm"), async_trait::async_trait)]
impl EthQuery for ReadContractRawQuery {
    type Output = Bytes;
    type Args = RawContractCallArgs;

    fn key(&self, args: &Self::Args, chain_id: u64) -> EthQueryKey {
        EthQueryKey::ReadContract {
            chain_id,
            address: args.address,
            data: args.data.clone(),
        }
    }

    async fn fetch<P>(
        &self,
        args: Self::Args,
        provider: P,
    ) -> Result<Self::Output, QueryError>
    where
        P: Provider + Clone + Send + Sync + 'static,
    {
        let tx = TransactionRequest::default()
            .to(args.address)
            .input(args.data.into());

        provider
            .call(tx)
            .await
            .map_err(|e| QueryError::Rpc(e.to_string()))
    }

    fn options(&self) -> QueryOptions {
        QueryOptions::default()
    }
}

/// Result of a single call in a batch read.
#[derive(Clone, Debug)]
pub struct BatchCallResult {
    /// Whether the call succeeded.
    pub success: bool,
    /// The return data (empty if failed).
    pub data: Bytes,
}

/// Arguments for a batch contract read using Multicall3.
#[derive(Clone, Debug)]
pub struct ReadContractsArgs {
    /// The contract calls to batch.
    pub calls: Vec<RawContractCallArgs>,
    /// Whether to allow individual calls to fail (default: true).
    pub allow_failure: bool,
}

impl Default for ReadContractsArgs {
    fn default() -> Self {
        Self {
            calls: Vec::new(),
            allow_failure: true,
        }
    }
}

impl ReadContractsArgs {
    /// Create new batch read args.
    pub fn new(calls: Vec<RawContractCallArgs>) -> Self {
        Self {
            calls,
            allow_failure: true,
        }
    }

    /// Set whether individual calls can fail.
    pub fn with_allow_failure(mut self, allow: bool) -> Self {
        self.allow_failure = allow;
        self
    }
}

impl From<Vec<RawContractCallArgs>> for ReadContractsArgs {
    fn from(calls: Vec<RawContractCallArgs>) -> Self {
        Self::new(calls)
    }
}

/// Query for batch reading from multiple contracts.
///
/// This executes multiple contract calls in parallel and returns all results.
/// Each call is independent, so failures in one don't affect others when
/// `allow_failure` is true.
#[derive(Clone, Copy, Debug, Default)]
pub struct ReadContractsRawQuery;

#[cfg_attr(target_family = "wasm", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_family = "wasm"), async_trait::async_trait)]
impl EthQuery for ReadContractsRawQuery {
    type Output = Vec<BatchCallResult>;
    type Args = ReadContractsArgs;

    fn key(&self, args: &Self::Args, chain_id: u64) -> EthQueryKey {
        // Create a hash of all the calls for the cache key
        let mut hasher = DefaultHasher::new();
        for call in &args.calls {
            call.address.hash(&mut hasher);
            call.data.hash(&mut hasher);
        }
        args.allow_failure.hash(&mut hasher);
        let calls_hash = hasher.finish();

        EthQueryKey::ReadContracts {
            chain_id,
            calls_hash,
        }
    }

    async fn fetch<P>(
        &self,
        args: Self::Args,
        provider: P,
    ) -> Result<Self::Output, QueryError>
    where
        P: Provider + Clone + Send + Sync + 'static,
    {
        if args.calls.is_empty() {
            return Ok(Vec::new());
        }

        // Execute all calls in parallel
        let futures: Vec<_> = args.calls.iter().map(|call| {
            let provider = provider.clone();
            let tx = TransactionRequest::default()
                .to(call.address)
                .input(call.data.clone().into());
            async move {
                provider.call(tx).await
            }
        }).collect();

        // Wait for all results
        let results = futures::future::join_all(futures).await;

        // Convert to batch results
        let batch_results: Vec<BatchCallResult> = results.into_iter().map(|result| {
            match result {
                Ok(data) => BatchCallResult {
                    success: true,
                    data,
                },
                Err(e) => BatchCallResult {
                    success: false,
                    data: Bytes::from(e.to_string().into_bytes()),
                },
            }
        }).collect();

        // If allow_failure is false, check for any failures
        if !args.allow_failure {
            for (i, result) in batch_results.iter().enumerate() {
                if !result.success {
                    return Err(QueryError::Rpc(format!(
                        "Call {} failed: {}",
                        i,
                        String::from_utf8_lossy(&result.data)
                    )));
                }
            }
        }

        Ok(batch_results)
    }

    fn options(&self) -> QueryOptions {
        // Batch queries shouldn't be cached by default since they're composite
        QueryOptions::no_cache()
    }
}
