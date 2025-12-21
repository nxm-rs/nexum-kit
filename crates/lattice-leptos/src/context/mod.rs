//! Context functions for reactive Ethereum data access.
//!
//! These are thin wrappers around [`eth_query`](crate::eth_query) using
//! the query structs from `lattice-core`.

use alloy::primitives::{Address, Bytes, B256};
use alloy::rpc::types::{Transaction, TransactionReceipt};
use alloy::sol_types::SolCall;
use leptos::prelude::*;

use lattice_core::queries::contract::{ContractCallArgs, RawContractCallArgs};
use crate::{
    eth_query, eth_query_global,
    BalanceQuery, BlockNumberQuery, GasPriceQuery, TransactionCountQuery,
    EnsNameQuery, EnsAddressQuery, EnsAvatarQuery,
    ReadContractQuery, ReadContractRawQuery,
    TransactionQuery, TransactionReceiptQuery,
    LeptosQueryState, U256,
};

mod account;

pub use account::{
    account, address, chain, chain_id,
    is_connected, is_connecting, is_reconnecting,
    connection_status,
};

// ============================================================================
// Connected queries (require wallet connection)
// ============================================================================

/// Fetch balance for an address on the current chain.
pub fn balance(address: Signal<Option<Address>>) -> LeptosQueryState<U256> {
    eth_query(BalanceQuery, address)
}

/// Fetch current block number.
pub fn block_number() -> LeptosQueryState<u64> {
    eth_query(BlockNumberQuery, Signal::derive(|| Some(())))
}

/// Fetch current gas price in wei.
pub fn gas_price() -> LeptosQueryState<u128> {
    eth_query(GasPriceQuery, Signal::derive(|| Some(())))
}

/// Fetch transaction count (nonce) for an address.
pub fn transaction_count(address: Signal<Option<Address>>) -> LeptosQueryState<u64> {
    eth_query(TransactionCountQuery, address)
}

/// Fetch transaction by hash.
pub fn transaction(hash: Signal<Option<B256>>) -> LeptosQueryState<Transaction> {
    eth_query(TransactionQuery, hash)
}

/// Fetch transaction receipt by hash.
pub fn transaction_receipt(hash: Signal<Option<B256>>) -> LeptosQueryState<TransactionReceipt> {
    eth_query(TransactionReceiptQuery, hash)
}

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
// Global queries (don't require wallet connection, use mainnet)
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
