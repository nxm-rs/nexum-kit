//! Context functions for reactive Ethereum data access.
//!
//! These are thin wrappers around [`eth_query`](crate::eth_query) using
//! the query structs from `lattice-core`.
//!
//! All query functions return builders that can be customized before building:
//!
//! ```rust,ignore
//! // Simple usage - call .build() to execute
//! let bal = balance(address).build();
//!
//! // With options
//! let bal = balance(address).at_block(BlockId::finalized()).build();
//!
//! // Using Into trait (works when type is inferred)
//! let bal: LeptosQueryState<U256> = balance(address).into();
//! ```

use alloy::primitives::{Address, Bytes, B256};
use alloy::rpc::types::{
    Block, BlockId, BlockTransactionsKind,
    Transaction, TransactionReceipt, TransactionRequest,
};
use alloy::sol_types::SolCall;
use leptos::prelude::*;

use lattice_core::queries::contract::{ContractCallArgs, RawContractCallArgs};
use lattice_core::{
    BalanceArgs, BlockArgs, BlockTransactionCountArgs, BytecodeArgs,
    EnsTextArgs, EstimateGasArgs, ProofArgs, StorageAtArgs, TransactionCountArgs,
};
use crate::{
    eth_query, eth_query_global,
    BalanceQuery, BlockNumberQuery, BlockQuery, BlockTransactionCountQuery,
    GasPriceQuery, TransactionCountQuery, TransactionConfirmationsQuery,
    EnsNameQuery, EnsAddressQuery, EnsAvatarQuery, EnsResolverQuery, EnsTextQuery,
    ReadContractQuery, ReadContractRawQuery,
    TransactionQuery, TransactionReceiptQuery,
    StorageAtQuery, BytecodeQuery, ProofQuery,
    LeptosQueryState, U256,
};

mod account;

pub use account::{
    account, address, chain, chain_id,
    is_connected, is_connecting, is_reconnecting,
    connection_status,
};

// ============================================================================
// Balance
// ============================================================================

/// Create a balance query builder.
///
/// # Example
///
/// ```rust,ignore
/// let bal = balance(address).build();
/// let bal = balance(address).at_block(BlockId::finalized()).build();
/// ```
pub fn balance(address: Signal<Option<Address>>) -> BalanceBuilder {
    BalanceBuilder { address, block_id: None }
}

/// Builder for configuring balance queries.
pub struct BalanceBuilder {
    address: Signal<Option<Address>>,
    block_id: Option<BlockId>,
}

impl BalanceBuilder {
    /// Query balance at a specific block.
    pub fn at_block(mut self, block_id: BlockId) -> Self {
        self.block_id = Some(block_id);
        self
    }

    /// Build and execute the query, returning reactive state.
    pub fn build(self) -> LeptosQueryState<U256> {
        let block_id = self.block_id;
        let address = self.address;
        let args = Signal::derive(move || {
            address.get().map(|addr| BalanceArgs { address: addr, block_id })
        });
        eth_query(BalanceQuery, args)
    }
}

impl From<BalanceBuilder> for LeptosQueryState<U256> {
    fn from(builder: BalanceBuilder) -> Self {
        builder.build()
    }
}

// ============================================================================
// Block queries
// ============================================================================

/// Fetch current block number.
pub fn block_number() -> LeptosQueryState<u64> {
    eth_query(BlockNumberQuery, Signal::derive(|| Some(())))
}

/// Create a block query builder.
///
/// # Example
///
/// ```rust,ignore
/// let blk = block(block_id).build();
/// let blk = block(block_id).with_transactions().build();
/// ```
pub fn block(block_id: Signal<Option<BlockId>>) -> BlockBuilder {
    BlockBuilder { block_id, kind: BlockTransactionsKind::Hashes }
}

/// Builder for configuring block queries.
pub struct BlockBuilder {
    block_id: Signal<Option<BlockId>>,
    kind: BlockTransactionsKind,
}

impl BlockBuilder {
    /// Include full transaction objects instead of just hashes.
    pub fn with_transactions(mut self) -> Self {
        self.kind = BlockTransactionsKind::Full;
        self
    }

    /// Build and execute the query, returning reactive state.
    pub fn build(self) -> LeptosQueryState<Block> {
        let kind = self.kind;
        let block_id = self.block_id;
        let args = Signal::derive(move || {
            block_id.get().map(|id| BlockArgs { block_id: id, kind })
        });
        eth_query(BlockQuery, args)
    }
}

impl From<BlockBuilder> for LeptosQueryState<Block> {
    fn from(builder: BlockBuilder) -> Self {
        builder.build()
    }
}

/// Fetch transaction count for a block.
pub fn block_transaction_count(block_id: Signal<Option<BlockId>>) -> LeptosQueryState<u64> {
    let args = Signal::derive(move || {
        block_id.get().map(|id| BlockTransactionCountArgs { block_id: id })
    });
    eth_query(BlockTransactionCountQuery, args)
}

// ============================================================================
// Gas queries
// ============================================================================

/// Fetch current gas price in wei.
pub fn gas_price() -> LeptosQueryState<u128> {
    eth_query(GasPriceQuery, Signal::derive(|| Some(())))
}

/// Estimate gas for a transaction.
pub fn estimate_gas(tx: Signal<Option<TransactionRequest>>) -> LeptosQueryState<u64> {
    let args = Signal::derive(move || tx.get().map(EstimateGasArgs::from));
    eth_query(crate::EstimateGasQuery, args)
}

// ============================================================================
// Transaction queries
// ============================================================================

/// Create a transaction count (nonce) query builder.
///
/// # Example
///
/// ```rust,ignore
/// let nonce = transaction_count(address).build();
/// let nonce = transaction_count(address).at_block(BlockId::pending()).build();
/// ```
pub fn transaction_count(address: Signal<Option<Address>>) -> TransactionCountBuilder {
    TransactionCountBuilder { address, block_id: None }
}

/// Builder for configuring transaction count queries.
pub struct TransactionCountBuilder {
    address: Signal<Option<Address>>,
    block_id: Option<BlockId>,
}

impl TransactionCountBuilder {
    /// Query transaction count at a specific block.
    pub fn at_block(mut self, block_id: BlockId) -> Self {
        self.block_id = Some(block_id);
        self
    }

    /// Build and execute the query, returning reactive state.
    pub fn build(self) -> LeptosQueryState<u64> {
        let block_id = self.block_id;
        let address = self.address;
        let args = Signal::derive(move || {
            address.get().map(|addr| TransactionCountArgs { address: addr, block_id })
        });
        eth_query(TransactionCountQuery, args)
    }
}

impl From<TransactionCountBuilder> for LeptosQueryState<u64> {
    fn from(builder: TransactionCountBuilder) -> Self {
        builder.build()
    }
}

/// Fetch transaction by hash.
pub fn transaction(hash: Signal<Option<B256>>) -> LeptosQueryState<Transaction> {
    eth_query(TransactionQuery, hash)
}

/// Fetch transaction receipt by hash.
pub fn transaction_receipt(hash: Signal<Option<B256>>) -> LeptosQueryState<TransactionReceipt> {
    eth_query(TransactionReceiptQuery, hash)
}

/// Fetch number of confirmations for a transaction.
pub fn transaction_confirmations(hash: Signal<Option<B256>>) -> LeptosQueryState<u64> {
    eth_query(TransactionConfirmationsQuery, hash)
}

// ============================================================================
// Storage queries
// ============================================================================

/// Create a storage query builder.
///
/// # Example
///
/// ```rust,ignore
/// let val = storage_at(address, slot).build();
/// let val = storage_at(address, slot).at_block(BlockId::finalized()).build();
/// ```
pub fn storage_at(address: Signal<Option<Address>>, slot: U256) -> StorageAtBuilder {
    StorageAtBuilder { address, slot, block_id: None }
}

/// Builder for configuring storage queries.
pub struct StorageAtBuilder {
    address: Signal<Option<Address>>,
    slot: U256,
    block_id: Option<BlockId>,
}

impl StorageAtBuilder {
    /// Query storage at a specific block.
    pub fn at_block(mut self, block_id: BlockId) -> Self {
        self.block_id = Some(block_id);
        self
    }

    /// Build and execute the query, returning reactive state.
    pub fn build(self) -> LeptosQueryState<U256> {
        let slot = self.slot;
        let block_id = self.block_id;
        let address = self.address;
        let args = Signal::derive(move || {
            address.get().map(|addr| StorageAtArgs { address: addr, slot, block_id })
        });
        eth_query(StorageAtQuery, args)
    }
}

impl From<StorageAtBuilder> for LeptosQueryState<U256> {
    fn from(builder: StorageAtBuilder) -> Self {
        builder.build()
    }
}

/// Create a bytecode query builder.
///
/// # Example
///
/// ```rust,ignore
/// let code = bytecode(address).build();
/// let code = bytecode(address).at_block(BlockId::finalized()).build();
/// ```
pub fn bytecode(address: Signal<Option<Address>>) -> BytecodeBuilder {
    BytecodeBuilder { address, block_id: None }
}

/// Builder for configuring bytecode queries.
pub struct BytecodeBuilder {
    address: Signal<Option<Address>>,
    block_id: Option<BlockId>,
}

impl BytecodeBuilder {
    /// Query bytecode at a specific block.
    pub fn at_block(mut self, block_id: BlockId) -> Self {
        self.block_id = Some(block_id);
        self
    }

    /// Build and execute the query, returning reactive state.
    pub fn build(self) -> LeptosQueryState<Bytes> {
        let block_id = self.block_id;
        let address = self.address;
        let args = Signal::derive(move || {
            address.get().map(|addr| BytecodeArgs { address: addr, block_id })
        });
        eth_query(BytecodeQuery, args)
    }
}

impl From<BytecodeBuilder> for LeptosQueryState<Bytes> {
    fn from(builder: BytecodeBuilder) -> Self {
        builder.build()
    }
}

/// Create a proof query builder (EIP-1186).
///
/// # Example
///
/// ```rust,ignore
/// let prf = proof(address, storage_keys).build();
/// let prf = proof(address, storage_keys).at_block(BlockId::finalized()).build();
/// ```
pub fn proof(address: Signal<Option<Address>>, storage_keys: Vec<B256>) -> ProofBuilder {
    ProofBuilder { address, storage_keys, block_id: None }
}

/// Builder for configuring proof queries.
pub struct ProofBuilder {
    address: Signal<Option<Address>>,
    storage_keys: Vec<B256>,
    block_id: Option<BlockId>,
}

impl ProofBuilder {
    /// Query proof at a specific block.
    pub fn at_block(mut self, block_id: BlockId) -> Self {
        self.block_id = Some(block_id);
        self
    }

    /// Build and execute the query, returning reactive state.
    pub fn build(self) -> LeptosQueryState<alloy::rpc::types::EIP1186AccountProofResponse> {
        let storage_keys = self.storage_keys;
        let block_id = self.block_id;
        let address = self.address;
        let args = Signal::derive(move || {
            address.get().map(|addr| ProofArgs {
                address: addr,
                storage_keys: storage_keys.clone(),
                block_id,
            })
        });
        eth_query(ProofQuery, args)
    }
}

impl From<ProofBuilder> for LeptosQueryState<alloy::rpc::types::EIP1186AccountProofResponse> {
    fn from(builder: ProofBuilder) -> Self {
        builder.build()
    }
}

// ============================================================================
// Contract queries
// ============================================================================

/// Read from a contract using typed ABI (via `sol!` macro).
pub fn read_contract<T>(args: Signal<Option<ContractCallArgs<T>>>) -> LeptosQueryState<T::Return>
where
    T: SolCall + Clone + Send + Sync + 'static,
    T::Return: Clone + Send + Sync + 'static,
{
    eth_query(ReadContractQuery::<T>::new(), args)
}

/// Read from a contract using raw calldata bytes.
pub fn read_contract_raw(args: Signal<Option<RawContractCallArgs>>) -> LeptosQueryState<Bytes> {
    eth_query(ReadContractRawQuery, args)
}

// ============================================================================
// ENS queries (mainnet only)
// ============================================================================

/// Resolve ENS name for an address (reverse lookup, mainnet only).
pub fn ens_name(address: Signal<Option<Address>>) -> LeptosQueryState<String> {
    eth_query_global(EnsNameQuery::default(), address)
}

/// Resolve address for an ENS name (forward lookup, mainnet only).
pub fn ens_address(name: Signal<Option<String>>) -> LeptosQueryState<Address> {
    eth_query_global(EnsAddressQuery::default(), name)
}

/// Fetch ENS avatar URL for an address (mainnet only).
pub fn ens_avatar(address: Signal<Option<Address>>) -> LeptosQueryState<String> {
    eth_query_global(EnsAvatarQuery::default(), address)
}

/// Fetch ENS resolver address for a name (mainnet only).
pub fn ens_resolver(name: Signal<Option<String>>) -> LeptosQueryState<Address> {
    eth_query_global(EnsResolverQuery::default(), name)
}

/// Fetch ENS text record (mainnet only).
pub fn ens_text(name: Signal<Option<String>>, key: String) -> LeptosQueryState<String> {
    let args = Signal::derive(move || {
        name.get().map(|n| EnsTextArgs::new(n, key.clone()))
    });
    eth_query_global(EnsTextQuery::default(), args)
}
