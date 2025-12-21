//! Transaction queries.

use alloy::primitives::{Address, B256};
use alloy::rpc::types::{BlockId, Transaction, TransactionReceipt};
use lattice_query::{QueryError, QueryOptions};

use crate::query_key::CacheBlockId;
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

/// Arguments for fetching an address's transaction count (nonce).
#[derive(Clone, Copy, Debug, Default)]
pub struct TransactionCountArgs {
    /// Address to query transaction count for.
    pub address: Address,
    /// Optional block to query at. None means latest.
    pub block_id: Option<BlockId>,
}

impl From<Address> for TransactionCountArgs {
    fn from(address: Address) -> Self {
        Self { address, ..Default::default() }
    }
}

/// Query for fetching an address's transaction count (nonce).
#[derive(Clone, Copy, Debug, Default)]
pub struct TransactionCountQuery;

#[cfg_attr(target_family = "wasm", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_family = "wasm"), async_trait::async_trait)]
impl EthQuery for TransactionCountQuery {
    type Output = u64;
    type Args = TransactionCountArgs;

    fn key(&self, args: &Self::Args, chain_id: u64) -> EthQueryKey {
        EthQueryKey::TransactionCount {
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
        let request = provider.get_transaction_count(args.address);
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

/// Query for getting the number of confirmations for a transaction.
///
/// Returns 0 if the transaction is still pending.
#[derive(Clone, Copy, Debug, Default)]
pub struct TransactionConfirmationsQuery;

#[cfg_attr(target_family = "wasm", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_family = "wasm"), async_trait::async_trait)]
impl EthQuery for TransactionConfirmationsQuery {
    type Output = u64;
    type Args = B256;

    fn key(&self, hash: &Self::Args, chain_id: u64) -> EthQueryKey {
        EthQueryKey::TransactionConfirmations {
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
        // Get receipt to find the block where tx was included
        let receipt = provider
            .get_transaction_receipt(hash)
            .await
            .map_err(|e| QueryError::Rpc(e.to_string()))?;

        let Some(receipt) = receipt else {
            // Transaction not yet mined - 0 confirmations
            return Ok(0);
        };

        // Get the block number from receipt
        let tx_block = receipt.block_number.unwrap_or(0);
        if tx_block == 0 {
            return Ok(0);
        }

        // Get current block number
        let current_block = provider
            .get_block_number()
            .await
            .map_err(|e| QueryError::Rpc(e.to_string()))?;

        // Calculate confirmations: current - tx_block + 1
        // (the +1 is because the tx's own block counts as 1 confirmation)
        Ok(current_block.saturating_sub(tx_block).saturating_add(1))
    }

    fn options(&self) -> QueryOptions {
        // Confirmations change every block - very volatile
        QueryOptions::volatile()
            .with_stale_time(std::time::Duration::from_secs(5))
    }
}
