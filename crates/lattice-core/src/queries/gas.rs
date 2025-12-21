//! Gas and fee queries.

use std::hash::{Hash, Hasher};
use std::collections::hash_map::DefaultHasher;

use alloy::eips::eip1559::Eip1559Estimation;
use alloy::rpc::types::{BlockNumberOrTag, FeeHistory, TransactionRequest};
use lattice_query::{QueryError, QueryOptions};

use crate::query_key::CacheBlockId;
use crate::{EthQueryKey, Provider};
use super::EthQuery;

/// Query for fetching the current gas price.
#[derive(Clone, Copy, Debug, Default)]
pub struct GasPriceQuery;

#[cfg_attr(target_family = "wasm", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_family = "wasm"), async_trait::async_trait)]
impl EthQuery for GasPriceQuery {
    type Output = u128;
    type Args = ();

    fn key(&self, _args: &Self::Args, chain_id: u64) -> EthQueryKey {
        EthQueryKey::GasPrice { chain_id }
    }

    async fn fetch<P>(
        &self,
        _args: Self::Args,
        provider: P,
    ) -> Result<Self::Output, QueryError>
    where
        P: Provider + Clone + Send + Sync + 'static,
    {
        provider
            .get_gas_price()
            .await
            .map_err(|e| QueryError::Rpc(e.to_string()))
    }

    fn options(&self) -> QueryOptions {
        QueryOptions::volatile()
    }
}

/// Arguments for fetching fee history.
#[derive(Clone, Debug)]
pub struct FeeHistoryArgs {
    /// Number of blocks to query (1-1024).
    pub block_count: u64,
    /// Last block to include in the range.
    pub last_block: BlockNumberOrTag,
    /// Percentiles to sample for priority fees (0-100).
    pub reward_percentiles: Vec<f64>,
}

impl Default for FeeHistoryArgs {
    fn default() -> Self {
        Self {
            block_count: 4,
            last_block: BlockNumberOrTag::Latest,
            reward_percentiles: vec![25.0, 50.0, 75.0],
        }
    }
}

/// Query for fetching historical fee data.
#[derive(Clone, Copy, Debug, Default)]
pub struct FeeHistoryQuery;

#[cfg_attr(target_family = "wasm", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_family = "wasm"), async_trait::async_trait)]
impl EthQuery for FeeHistoryQuery {
    type Output = FeeHistory;
    type Args = FeeHistoryArgs;

    fn key(&self, args: &Self::Args, chain_id: u64) -> EthQueryKey {
        use alloy::rpc::types::BlockId;
        EthQueryKey::FeeHistory {
            chain_id,
            block_count: args.block_count,
            last_block: CacheBlockId::from(BlockId::from(args.last_block)),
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
        provider
            .get_fee_history(args.block_count, args.last_block, &args.reward_percentiles)
            .await
            .map_err(|e| QueryError::Rpc(e.to_string()))
    }

    fn options(&self) -> QueryOptions {
        QueryOptions::volatile()
    }
}

/// Query for estimating EIP-1559 fees (maxFeePerGas and maxPriorityFeePerGas).
#[derive(Clone, Copy, Debug, Default)]
pub struct EstimateFeesPerGasQuery;

#[cfg_attr(target_family = "wasm", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_family = "wasm"), async_trait::async_trait)]
impl EthQuery for EstimateFeesPerGasQuery {
    type Output = Eip1559Estimation;
    type Args = ();

    fn key(&self, _args: &Self::Args, chain_id: u64) -> EthQueryKey {
        EthQueryKey::EstimateFeesPerGas { chain_id }
    }

    async fn fetch<P>(
        &self,
        _args: Self::Args,
        provider: P,
    ) -> Result<Self::Output, QueryError>
    where
        P: Provider + Clone + Send + Sync + 'static,
    {
        provider
            .estimate_eip1559_fees()
            .await
            .map_err(|e| QueryError::Rpc(e.to_string()))
    }

    fn options(&self) -> QueryOptions {
        QueryOptions::volatile()
    }
}

/// Arguments for estimating gas for a transaction.
#[derive(Clone, Debug, Default)]
pub struct EstimateGasArgs {
    /// The transaction request to estimate gas for.
    pub tx: TransactionRequest,
}

impl From<TransactionRequest> for EstimateGasArgs {
    fn from(tx: TransactionRequest) -> Self {
        Self { tx }
    }
}

/// Query for estimating gas required for a transaction.
///
/// Note: Results are not cached as gas estimates depend on current chain state.
#[derive(Clone, Copy, Debug, Default)]
pub struct EstimateGasQuery;

#[cfg_attr(target_family = "wasm", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_family = "wasm"), async_trait::async_trait)]
impl EthQuery for EstimateGasQuery {
    type Output = u64;
    type Args = EstimateGasArgs;

    fn key(&self, args: &Self::Args, chain_id: u64) -> EthQueryKey {
        // Create a simple hash of the transaction request for cache key uniqueness
        let mut hasher = DefaultHasher::new();
        format!("{:?}", args.tx).hash(&mut hasher);
        let request_hash = hasher.finish();

        EthQueryKey::EstimateGas {
            chain_id,
            request_hash,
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
        provider
            .estimate_gas(args.tx)
            .await
            .map_err(|e| QueryError::Rpc(e.to_string()))
    }

    fn options(&self) -> QueryOptions {
        // Don't cache gas estimates - they depend on current chain state
        QueryOptions::no_cache()
    }
}
