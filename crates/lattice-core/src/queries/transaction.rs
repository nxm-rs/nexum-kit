//! Transaction queries.

use alloy::primitives::B256;
use alloy::rpc::types::{Transaction, TransactionReceipt};
use lattice_query::{QueryError, QueryOptions};

use crate::{EthQueryKey, Provider};
use super::EthQuery;

/// Query for fetching a transaction by hash.
#[derive(Clone, Copy, Debug, Default)]
pub struct TransactionQuery;

#[cfg_attr(target_family = "wasm", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_family = "wasm"), async_trait::async_trait)]
impl EthQuery for TransactionQuery {
    type Output = Transaction;
    type Args = B256;

    fn key(&self, hash: &Self::Args, chain_id: u64) -> EthQueryKey {
        EthQueryKey::Transaction {
            chain_id,
            hash: *hash,
        }
    }

    async fn fetch<P>(
        &self,
        hash: Self::Args,
        provider: P,
    ) -> Result<Self::Output, QueryError>
    where
        P: Provider + Clone + Send + Sync + 'static,
    {
        provider
            .get_transaction_by_hash(hash)
            .await
            .map_err(|e| QueryError::Rpc(e.to_string()))?
            .ok_or_else(|| QueryError::NotFound("Transaction not found".to_string()))
    }

    fn options(&self) -> QueryOptions {
        QueryOptions::default()
    }
}

/// Query for fetching a transaction receipt.
#[derive(Clone, Copy, Debug, Default)]
pub struct TransactionReceiptQuery;

#[cfg_attr(target_family = "wasm", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_family = "wasm"), async_trait::async_trait)]
impl EthQuery for TransactionReceiptQuery {
    type Output = TransactionReceipt;
    type Args = B256;

    fn key(&self, hash: &Self::Args, chain_id: u64) -> EthQueryKey {
        EthQueryKey::TransactionReceipt {
            chain_id,
            hash: *hash,
        }
    }

    async fn fetch<P>(
        &self,
        hash: Self::Args,
        provider: P,
    ) -> Result<Self::Output, QueryError>
    where
        P: Provider + Clone + Send + Sync + 'static,
    {
        provider
            .get_transaction_receipt(hash)
            .await
            .map_err(|e| QueryError::Rpc(e.to_string()))?
            .ok_or_else(|| QueryError::NotFound("Receipt not found".to_string()))
    }

    fn options(&self) -> QueryOptions {
        QueryOptions::default()
    }
}
