//! Ethereum-specific query key types for cache identification.

use alloy::primitives::Address;

/// Unique identifier for a cached Ethereum query.
///
/// Each query type has its own key variant with the parameters
/// that uniquely identify the query.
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
            EthQueryKey::Balance { .. } | EthQueryKey::BlockNumber { .. }
        )
    }

    /// Get the chain ID if this is a chain-specific query.
    pub fn chain_id(&self) -> Option<u64> {
        match self {
            EthQueryKey::Balance { chain_id, .. } => Some(*chain_id),
            EthQueryKey::BlockNumber { chain_id } => Some(*chain_id),
            _ => None,
        }
    }

    /// Get the address if this query is address-specific.
    pub fn address(&self) -> Option<Address> {
        match self {
            EthQueryKey::Balance { address, .. } => Some(*address),
            EthQueryKey::EnsName { address } => Some(*address),
            EthQueryKey::EnsAvatar { address } => Some(*address),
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

impl EthQueryCacheExt for lattice_query::QueryCache<EthQueryKey> {
    fn invalidate_chain(&self, chain_id: u64) {
        tracing::info!(target: "nexum_kit::query", chain_id, "invalidate chain");
        self.invalidate_matching(|key| key.chain_id() == Some(chain_id));
    }

    fn invalidate_address(&self, address: Address) {
        tracing::info!(target: "nexum_kit::query", ?address, "invalidate address");
        self.invalidate_matching(|key| key.address() == Some(address));
    }
}
