//! Storage and bytecode queries.

use std::hash::{Hash, Hasher};
use std::collections::hash_map::DefaultHasher;

use alloy::primitives::{Address, Bytes, U256, B256};
use alloy::rpc::types::{BlockId, EIP1186AccountProofResponse};
use lattice_query::{QueryError, QueryOptions};

use crate::query_key::CacheBlockId;
use crate::{EthQueryKey, Provider};
use super::EthQuery;

/// Arguments for getting storage at a specific slot.
#[derive(Clone, Debug)]
pub struct StorageAtArgs {
    /// Contract address.
    pub address: Address,
    /// Storage slot (key).
    pub slot: U256,
    /// Block to query at.
    pub block_id: Option<BlockId>,
}

impl StorageAtArgs {
    /// Create new storage query args.
    pub fn new(address: Address, slot: U256) -> Self {
        Self {
            address,
            slot,
            block_id: None,
        }
    }

    /// Set the block ID.
    pub fn at_block(mut self, block_id: BlockId) -> Self {
        self.block_id = Some(block_id);
        self
    }
}

impl From<(Address, U256)> for StorageAtArgs {
    fn from((address, slot): (Address, U256)) -> Self {
        Self::new(address, slot)
    }
}

/// Query for getting storage value at a specific slot.
#[derive(Clone, Copy, Debug, Default)]
pub struct StorageAtQuery;

#[cfg_attr(target_family = "wasm", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_family = "wasm"), async_trait::async_trait)]
impl EthQuery for StorageAtQuery {
    type Output = U256;
    type Args = StorageAtArgs;

    fn key(&self, args: &Self::Args, chain_id: u64) -> EthQueryKey {
        EthQueryKey::StorageAt {
            chain_id,
            address: args.address,
            slot: args.slot,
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
        let mut req = provider.get_storage_at(args.address, args.slot);
        if let Some(block_id) = args.block_id {
            req = req.block_id(block_id);
        }

        req.await.map_err(|e| QueryError::Rpc(e.to_string()))
    }

    fn options(&self) -> QueryOptions {
        QueryOptions::default()
    }
}

/// Arguments for getting contract bytecode.
#[derive(Clone, Debug)]
pub struct BytecodeArgs {
    /// Contract address.
    pub address: Address,
    /// Block to query at.
    pub block_id: Option<BlockId>,
}

impl BytecodeArgs {
    /// Create new bytecode query args.
    pub fn new(address: Address) -> Self {
        Self {
            address,
            block_id: None,
        }
    }

    /// Set the block ID.
    pub fn at_block(mut self, block_id: BlockId) -> Self {
        self.block_id = Some(block_id);
        self
    }
}

impl From<Address> for BytecodeArgs {
    fn from(address: Address) -> Self {
        Self::new(address)
    }
}

/// Query for getting contract bytecode.
#[derive(Clone, Copy, Debug, Default)]
pub struct BytecodeQuery;

#[cfg_attr(target_family = "wasm", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_family = "wasm"), async_trait::async_trait)]
impl EthQuery for BytecodeQuery {
    type Output = Bytes;
    type Args = BytecodeArgs;

    fn key(&self, args: &Self::Args, chain_id: u64) -> EthQueryKey {
        EthQueryKey::Bytecode {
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
        let mut req = provider.get_code_at(args.address);
        if let Some(block_id) = args.block_id {
            req = req.block_id(block_id);
        }

        req.await.map_err(|e| QueryError::Rpc(e.to_string()))
    }

    fn options(&self) -> QueryOptions {
        // Bytecode rarely changes (only via SELFDESTRUCT/CREATE2)
        QueryOptions::stable()
    }
}

/// Arguments for getting account and storage proof.
#[derive(Clone, Debug)]
pub struct ProofArgs {
    /// Account address.
    pub address: Address,
    /// Storage keys to prove.
    pub storage_keys: Vec<B256>,
    /// Block to query at.
    pub block_id: Option<BlockId>,
}

impl ProofArgs {
    /// Create new proof query args.
    pub fn new(address: Address, storage_keys: Vec<B256>) -> Self {
        Self {
            address,
            storage_keys,
            block_id: None,
        }
    }

    /// Set the block ID.
    pub fn at_block(mut self, block_id: BlockId) -> Self {
        self.block_id = Some(block_id);
        self
    }
}

impl From<(Address, Vec<B256>)> for ProofArgs {
    fn from((address, storage_keys): (Address, Vec<B256>)) -> Self {
        Self::new(address, storage_keys)
    }
}

/// Query for getting account and storage proofs (EIP-1186).
#[derive(Clone, Copy, Debug, Default)]
pub struct ProofQuery;

#[cfg_attr(target_family = "wasm", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_family = "wasm"), async_trait::async_trait)]
impl EthQuery for ProofQuery {
    type Output = EIP1186AccountProofResponse;
    type Args = ProofArgs;

    fn key(&self, args: &Self::Args, chain_id: u64) -> EthQueryKey {
        // Hash the storage keys for cache key uniqueness
        let mut hasher = DefaultHasher::new();
        args.storage_keys.hash(&mut hasher);
        let keys_hash = hasher.finish();

        EthQueryKey::Proof {
            chain_id,
            address: args.address,
            keys_hash,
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
        let mut req = provider.get_proof(args.address, args.storage_keys);
        if let Some(block_id) = args.block_id {
            req = req.block_id(block_id);
        }

        req.await.map_err(|e| QueryError::Rpc(e.to_string()))
    }

    fn options(&self) -> QueryOptions {
        QueryOptions::default()
    }
}
