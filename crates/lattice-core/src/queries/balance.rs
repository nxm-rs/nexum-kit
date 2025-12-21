//! Balance query.

use alloy::primitives::{Address, U256};
use alloy::rpc::types::BlockId;
use lattice_query::{QueryError, QueryOptions};

use crate::query_key::CacheBlockId;
use crate::{EthQueryKey, Provider};
use super::EthQuery;

/// Arguments for fetching an address's balance.
#[derive(Clone, Copy, Debug, Default)]
pub struct BalanceArgs {
    /// Address to query balance for.
    pub address: Address,
    /// Optional block to query at. None means latest.
    pub block_id: Option<BlockId>,
}

impl From<Address> for BalanceArgs {
    fn from(address: Address) -> Self {
        Self { address, ..Default::default() }
    }
}

/// Query for fetching an address's balance.
#[derive(Clone, Copy, Debug, Default)]
pub struct BalanceQuery;

#[cfg_attr(target_family = "wasm", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_family = "wasm"), async_trait::async_trait)]
impl EthQuery for BalanceQuery {
    type Output = U256;
    type Args = BalanceArgs;

    fn key(&self, args: &Self::Args, chain_id: u64) -> EthQueryKey {
        EthQueryKey::Balance {
            chain_id,
            address: args.address,
            block_id: CacheBlockId::from(args.block_id),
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
        let request = provider.get_balance(args.address);
        let request = match args.block_id {
            Some(id) => request.block_id(id),
            None => request,
        };
        request.await.map_err(|e| QueryError::Rpc(e.to_string()))
    }

    fn options(&self) -> QueryOptions {
        QueryOptions::volatile()
    }
}
