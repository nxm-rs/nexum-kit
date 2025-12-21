//! Block and network queries.

use alloy::primitives::Address;
use lattice_query::{QueryError, QueryOptions};

use crate::{EthQueryKey, Provider};
use super::EthQuery;

/// Query for fetching the current block number.
#[derive(Clone, Copy, Debug, Default)]
pub struct BlockNumberQuery;

#[cfg_attr(target_family = "wasm", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_family = "wasm"), async_trait::async_trait)]
impl EthQuery for BlockNumberQuery {
    type Output = u64;
    type Args = ();

    fn key(&self, _args: &Self::Args, chain_id: u64) -> EthQueryKey {
        EthQueryKey::BlockNumber { chain_id }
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
            .get_block_number()
            .await
            .map_err(|e| QueryError::Rpc(e.to_string()))
    }

    fn options(&self) -> QueryOptions {
        QueryOptions::volatile()
    }
}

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

/// Query for fetching an address's transaction count (nonce).
#[derive(Clone, Copy, Debug, Default)]
pub struct TransactionCountQuery;

#[cfg_attr(target_family = "wasm", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_family = "wasm"), async_trait::async_trait)]
impl EthQuery for TransactionCountQuery {
    type Output = u64;
    type Args = Address;

    fn key(&self, address: &Self::Args, chain_id: u64) -> EthQueryKey {
        EthQueryKey::TransactionCount {
            chain_id,
            address: *address,
        }
    }

    async fn fetch<P>(
        &self,
        address: Self::Args,
        provider: P,
    ) -> Result<Self::Output, QueryError>
    where
        P: Provider + Clone + Send + Sync + 'static,
    {
        provider
            .get_transaction_count(address)
            .await
            .map_err(|e| QueryError::Rpc(e.to_string()))
    }

    fn options(&self) -> QueryOptions {
        QueryOptions::volatile()
    }
}
