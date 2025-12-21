//! Balance query.

use alloy::primitives::{Address, U256};
use lattice_query::{QueryError, QueryOptions};

use crate::{EthQueryKey, Provider};
use super::EthQuery;

/// Query for fetching an address's balance.
#[derive(Clone, Copy, Debug, Default)]
pub struct BalanceQuery;

#[cfg_attr(target_family = "wasm", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_family = "wasm"), async_trait::async_trait)]
impl EthQuery for BalanceQuery {
    type Output = U256;
    type Args = Address;

    fn key(&self, address: &Self::Args, chain_id: u64) -> EthQueryKey {
        EthQueryKey::Balance {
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
            .get_balance(address)
            .await
            .map_err(|e| QueryError::Rpc(e.to_string()))
    }

    fn options(&self) -> QueryOptions {
        QueryOptions::volatile()
    }
}
