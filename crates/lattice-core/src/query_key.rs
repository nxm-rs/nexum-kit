//! Ethereum-specific query key types for cache identification.
//!
//! This module provides `EthQueryKey`, a standard set of query keys for
//! common Ethereum operations like balance lookups and ENS resolution.

use alloy::primitives::{Address, Bytes, B256};
use lattice_query::QueryCache;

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

    /// Block number for a chain.
    BlockNumber {
        /// Chain ID to query block number for.
        chain_id: u64,
    },

    /// Gas price for a chain.
    GasPrice {
        /// Chain ID to query gas price for.
        chain_id: u64,
    },

    /// Transaction count (nonce) for an address on a chain.
    TransactionCount {
        /// Chain ID where the count is queried.
        chain_id: u64,
        /// Address to query transaction count for.
        address: Address,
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
                | EthQueryKey::GasPrice { .. }
                | EthQueryKey::TransactionCount { .. }
                | EthQueryKey::ReadContract { .. }
                | EthQueryKey::Transaction { .. }
                | EthQueryKey::TransactionReceipt { .. }
        )
    }

    /// Get the chain ID if this is a chain-specific query.
    pub fn chain_id(&self) -> Option<u64> {
        match self {
            EthQueryKey::Balance { chain_id, .. } => Some(*chain_id),
            EthQueryKey::BlockNumber { chain_id } => Some(*chain_id),
            EthQueryKey::GasPrice { chain_id } => Some(*chain_id),
            EthQueryKey::TransactionCount { chain_id, .. } => Some(*chain_id),
            EthQueryKey::ReadContract { chain_id, .. } => Some(*chain_id),
            EthQueryKey::Transaction { chain_id, .. } => Some(*chain_id),
            EthQueryKey::TransactionReceipt { chain_id, .. } => Some(*chain_id),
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
