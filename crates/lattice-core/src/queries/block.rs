//! Block queries.

use alloy::rpc::types::{Block, BlockId, BlockTransactionsKind};
use lattice_query::{QueryError, QueryOptions};

use crate::query_key::CacheBlockId;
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

/// Arguments for fetching a block.
#[derive(Clone, Copy, Debug)]
pub struct BlockArgs {
    /// Block identifier (number, hash, or tag).
    pub block_id: BlockId,
    /// Whether to include full transactions or just hashes.
    pub kind: BlockTransactionsKind,
}

impl Default for BlockArgs {
    fn default() -> Self {
        Self {
            block_id: BlockId::latest(),
            kind: BlockTransactionsKind::Hashes,
        }
    }
}

impl From<BlockId> for BlockArgs {
    fn from(block_id: BlockId) -> Self {
        Self { block_id, ..Default::default() }
    }
}

impl From<u64> for BlockArgs {
    fn from(number: u64) -> Self {
        Self { block_id: BlockId::number(number), ..Default::default() }
    }
}

/// Query for fetching a block by its identifier.
#[derive(Clone, Copy, Debug, Default)]
pub struct BlockQuery;

#[cfg_attr(target_family = "wasm", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_family = "wasm"), async_trait::async_trait)]
impl EthQuery for BlockQuery {
    type Output = Block;
    type Args = BlockArgs;

    fn key(&self, args: &Self::Args, chain_id: u64) -> EthQueryKey {
        EthQueryKey::Block {
            chain_id,
            block_id: CacheBlockId::from(args.block_id),
            include_transactions: matches!(args.kind, BlockTransactionsKind::Full),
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
            .get_block(args.block_id)
            .kind(args.kind)
            .await
            .map_err(|e| QueryError::Rpc(e.to_string()))?
            .ok_or_else(|| QueryError::NotFound("Block not found".to_string()))
    }

    fn options(&self) -> QueryOptions {
        // Historical blocks are immutable, so they can be cached longer
        QueryOptions::default()
    }
}

/// Arguments for fetching block transaction count.
#[derive(Clone, Copy, Debug)]
pub struct BlockTransactionCountArgs {
    /// Block identifier.
    pub block_id: BlockId,
}

impl Default for BlockTransactionCountArgs {
    fn default() -> Self {
        Self {
            block_id: BlockId::latest(),
        }
    }
}

impl From<BlockId> for BlockTransactionCountArgs {
    fn from(block_id: BlockId) -> Self {
        Self { block_id }
    }
}

impl From<u64> for BlockTransactionCountArgs {
    fn from(number: u64) -> Self {
        Self { block_id: BlockId::number(number) }
    }
}

/// Query for fetching the transaction count for a block.
#[derive(Clone, Copy, Debug, Default)]
pub struct BlockTransactionCountQuery;

#[cfg_attr(target_family = "wasm", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_family = "wasm"), async_trait::async_trait)]
impl EthQuery for BlockTransactionCountQuery {
    type Output = u64;
    type Args = BlockTransactionCountArgs;

    fn key(&self, args: &Self::Args, chain_id: u64) -> EthQueryKey {
        EthQueryKey::BlockTransactionCount {
            chain_id,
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
        match args.block_id {
            BlockId::Hash(hash) => provider
                .get_block_transaction_count_by_hash(hash.block_hash)
                .await
                .map_err(|e| QueryError::Rpc(e.to_string()))?
                .ok_or_else(|| QueryError::NotFound("Block not found".to_string())),
            BlockId::Number(number) => provider
                .get_block_transaction_count_by_number(number)
                .await
                .map_err(|e| QueryError::Rpc(e.to_string()))?
                .ok_or_else(|| QueryError::NotFound("Block not found".to_string())),
        }
    }

    fn options(&self) -> QueryOptions {
        QueryOptions::default()
    }
}
