//! Ethereum-specific query key types for cache identification.
//!
//! This module provides `EthQueryKey`, a standard set of query keys for
//! common Ethereum operations like balance lookups and ENS resolution.

use alloy::primitives::{Address, Bytes, B256, U256};
use alloy::rpc::types::BlockId;
use lattice_query::QueryCache;

/// A hashable block identifier for use in cache keys.
///
/// This mirrors [`BlockId`] but implements `Hash` for cache key usage.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CacheBlockId {
    /// Block by hash.
    Hash(B256),
    /// Block by number.
    Number(u64),
    /// Latest block.
    Latest,
    /// Finalized block.
    Finalized,
    /// Safe block.
    Safe,
    /// Earliest block (genesis).
    Earliest,
    /// Pending block.
    Pending,
}

impl From<BlockId> for CacheBlockId {
    fn from(block_id: BlockId) -> Self {
        use alloy::rpc::types::BlockNumberOrTag;
        match block_id {
            BlockId::Hash(h) => CacheBlockId::Hash(h.block_hash),
            BlockId::Number(n) => match n {
                BlockNumberOrTag::Latest => CacheBlockId::Latest,
                BlockNumberOrTag::Finalized => CacheBlockId::Finalized,
                BlockNumberOrTag::Safe => CacheBlockId::Safe,
                BlockNumberOrTag::Earliest => CacheBlockId::Earliest,
                BlockNumberOrTag::Pending => CacheBlockId::Pending,
                BlockNumberOrTag::Number(num) => CacheBlockId::Number(num),
            },
        }
    }
}

impl From<Option<BlockId>> for CacheBlockId {
    fn from(block_id: Option<BlockId>) -> Self {
        block_id.map(CacheBlockId::from).unwrap_or(CacheBlockId::Latest)
    }
}

/// Unique identifier for a cached Ethereum query.
///
/// Each query type has its own key variant with the parameters
/// that uniquely identify the query. This enum implements `QueryKey`
/// via the blanket implementation.
///
/// # Example
///
/// ```rust,ignore
/// use lattice_core::EthQueryKey;
/// use lattice_query::QueryCache;
///
/// let cache: QueryCache<EthQueryKey> = QueryCache::new();
/// cache.set(
///     EthQueryKey::Balance { chain_id: 1, address },
///     balance_value,
///     &QueryOptions::volatile(),
/// );
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum EthQueryKey {
    /// Balance for an address on a specific chain.
    Balance {
        /// Chain ID where the balance is queried.
        chain_id: u64,
        /// Address to query balance for.
        address: Address,
        /// Block to query at.
        block_id: CacheBlockId,
    },

    /// ENS name for an address (always mainnet).
    EnsName {
        /// Address to resolve ENS name for.
        address: Address,
    },

    /// ENS avatar URL for an address.
    EnsAvatar {
        /// Address to resolve ENS avatar for.
        address: Address,
    },

    /// ENS address resolution (name to address).
    EnsAddress {
        /// ENS name to resolve.
        name: String,
    },

    /// ENS resolver address for a name.
    EnsResolver {
        /// ENS name to get resolver for.
        name: String,
    },

    /// ENS text record lookup.
    EnsText {
        /// ENS name.
        name: String,
        /// Text record key (e.g., "url", "email", "description").
        key: String,
    },

    /// Block number for a chain.
    BlockNumber {
        /// Chain ID to query block number for.
        chain_id: u64,
    },

    /// Block data for a specific block.
    Block {
        /// Chain ID where the block is queried.
        chain_id: u64,
        /// Block identifier (number, hash, or tag).
        block_id: CacheBlockId,
        /// Whether to include full transactions.
        include_transactions: bool,
    },

    /// Transaction count for a block.
    BlockTransactionCount {
        /// Chain ID where the block is queried.
        chain_id: u64,
        /// Block identifier.
        block_id: CacheBlockId,
    },

    /// Gas price for a chain.
    GasPrice {
        /// Chain ID to query gas price for.
        chain_id: u64,
    },

    /// Fee history for a chain.
    FeeHistory {
        /// Chain ID to query fee history for.
        chain_id: u64,
        /// Number of blocks to query.
        block_count: u64,
        /// Last block to include.
        last_block: CacheBlockId,
    },

    /// EIP-1559 fee estimation for a chain.
    EstimateFeesPerGas {
        /// Chain ID to estimate fees for.
        chain_id: u64,
    },

    /// Gas estimation for a transaction.
    /// Note: This is typically not cached as it depends on current state.
    EstimateGas {
        /// Chain ID to estimate gas for.
        chain_id: u64,
        /// Hash of the transaction request parameters (for uniqueness).
        request_hash: u64,
    },

    /// Transaction count (nonce) for an address on a chain.
    TransactionCount {
        /// Chain ID where the count is queried.
        chain_id: u64,
        /// Address to query transaction count for.
        address: Address,
        /// Block to query at.
        block_id: CacheBlockId,
    },

    /// Read from a contract (view/pure function).
    ReadContract {
        /// Chain ID where the contract is deployed.
        chain_id: u64,
        /// Contract address.
        address: Address,
        /// Encoded call data (function selector + args).
        data: Bytes,
    },

    /// Batch read from multiple contracts using Multicall3.
    ReadContracts {
        /// Chain ID where the contracts are deployed.
        chain_id: u64,
        /// Hash of all call data for uniqueness.
        calls_hash: u64,
    },

    /// Get a transaction by hash.
    Transaction {
        /// Chain ID where the transaction was sent.
        chain_id: u64,
        /// Transaction hash.
        hash: B256,
    },

    /// Get a transaction receipt.
    TransactionReceipt {
        /// Chain ID where the transaction was sent.
        chain_id: u64,
        /// Transaction hash.
        hash: B256,
    },

    /// Get transaction confirmations count.
    TransactionConfirmations {
        /// Chain ID where the transaction was sent.
        chain_id: u64,
        /// Transaction hash.
        hash: B256,
    },

    /// Storage value at a specific slot.
    StorageAt {
        /// Chain ID where the storage is queried.
        chain_id: u64,
        /// Contract address.
        address: Address,
        /// Storage slot.
        slot: U256,
        /// Block to query at.
        block_id: CacheBlockId,
    },

    /// Contract bytecode.
    Bytecode {
        /// Chain ID where the contract is deployed.
        chain_id: u64,
        /// Contract address.
        address: Address,
        /// Block to query at.
        block_id: CacheBlockId,
    },

    /// Account and storage proof (EIP-1186).
    Proof {
        /// Chain ID where the proof is queried.
        chain_id: u64,
        /// Account address.
        address: Address,
        /// Hash of storage keys being proved.
        keys_hash: u64,
        /// Block to query at.
        block_id: CacheBlockId,
    },

    /// Custom query with string key.
    ///
    /// Use this for application-specific queries.
    Custom(String),
}

impl EthQueryKey {
    /// Check if this query is chain-specific.
    ///
    /// Chain-specific queries should be invalidated on chain switch.
    pub fn is_chain_specific(&self) -> bool {
        matches!(
            self,
            EthQueryKey::Balance { .. }
                | EthQueryKey::BlockNumber { .. }
                | EthQueryKey::Block { .. }
                | EthQueryKey::BlockTransactionCount { .. }
                | EthQueryKey::GasPrice { .. }
                | EthQueryKey::FeeHistory { .. }
                | EthQueryKey::EstimateFeesPerGas { .. }
                | EthQueryKey::EstimateGas { .. }
                | EthQueryKey::TransactionCount { .. }
                | EthQueryKey::ReadContract { .. }
                | EthQueryKey::ReadContracts { .. }
                | EthQueryKey::Transaction { .. }
                | EthQueryKey::TransactionReceipt { .. }
                | EthQueryKey::TransactionConfirmations { .. }
                | EthQueryKey::StorageAt { .. }
                | EthQueryKey::Bytecode { .. }
                | EthQueryKey::Proof { .. }
        )
    }

    /// Get the chain ID if this is a chain-specific query.
    pub fn chain_id(&self) -> Option<u64> {
        match self {
            EthQueryKey::Balance { chain_id, .. } => Some(*chain_id),
            EthQueryKey::BlockNumber { chain_id } => Some(*chain_id),
            EthQueryKey::Block { chain_id, .. } => Some(*chain_id),
            EthQueryKey::BlockTransactionCount { chain_id, .. } => Some(*chain_id),
            EthQueryKey::GasPrice { chain_id } => Some(*chain_id),
            EthQueryKey::FeeHistory { chain_id, .. } => Some(*chain_id),
            EthQueryKey::EstimateFeesPerGas { chain_id } => Some(*chain_id),
            EthQueryKey::EstimateGas { chain_id, .. } => Some(*chain_id),
            EthQueryKey::TransactionCount { chain_id, .. } => Some(*chain_id),
            EthQueryKey::ReadContract { chain_id, .. } => Some(*chain_id),
            EthQueryKey::ReadContracts { chain_id, .. } => Some(*chain_id),
            EthQueryKey::Transaction { chain_id, .. } => Some(*chain_id),
            EthQueryKey::TransactionReceipt { chain_id, .. } => Some(*chain_id),
            EthQueryKey::TransactionConfirmations { chain_id, .. } => Some(*chain_id),
            EthQueryKey::StorageAt { chain_id, .. } => Some(*chain_id),
            EthQueryKey::Bytecode { chain_id, .. } => Some(*chain_id),
            EthQueryKey::Proof { chain_id, .. } => Some(*chain_id),
            _ => None,
        }
    }

    /// Get the address if this query is address-specific.
    pub fn address(&self) -> Option<Address> {
        match self {
            EthQueryKey::Balance { address, .. } => Some(*address),
            EthQueryKey::EnsName { address } => Some(*address),
            EthQueryKey::EnsAvatar { address } => Some(*address),
            EthQueryKey::TransactionCount { address, .. } => Some(*address),
            EthQueryKey::ReadContract { address, .. } => Some(*address),
            EthQueryKey::StorageAt { address, .. } => Some(*address),
            EthQueryKey::Bytecode { address, .. } => Some(*address),
            EthQueryKey::Proof { address, .. } => Some(*address),
            _ => None,
        }
    }
}

/// Extension trait for QueryCache with Ethereum-specific invalidation helpers.
pub trait EthQueryCacheExt {
    /// Invalidate all queries for a specific chain.
    fn invalidate_chain(&self, chain_id: u64);

    /// Invalidate all queries for a specific address.
    fn invalidate_address(&self, address: Address);
}

impl<S: lattice_query::CacheStorage<EthQueryKey>> EthQueryCacheExt for QueryCache<EthQueryKey, S> {
    fn invalidate_chain(&self, chain_id: u64) {
        tracing::info!(target: "lattice_core::query", chain_id, "invalidate chain");
        self.invalidate_matching(|key| key.chain_id() == Some(chain_id));
    }

    fn invalidate_address(&self, address: Address) {
        tracing::info!(target: "lattice_core::query", ?address, "invalidate address");
        self.invalidate_matching(|key| key.address() == Some(address));
    }
}

/// Type alias for Ethereum query cache with default storage.
pub type EthQueryCache = QueryCache<EthQueryKey>;
