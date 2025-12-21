//! Framework-agnostic query definitions.
//!
//! This module provides the [`EthQuery`] trait and implementations for
//! common Ethereum queries. Framework crates use these with their own
//! reactive `query()` function.
//!
//! # Example
//!
//! ```rust,ignore
//! use lattice_core::queries::{EthQuery, BalanceQuery};
//!
//! // In a framework crate:
//! pub fn balance(address: Signal<Option<Address>>) -> QueryState<U256> {
//!     query(BalanceQuery, address)
//! }
//! ```

mod traits;
mod balance;
mod block;
mod ens;
mod gas;
pub mod contract;
mod storage;
mod transaction;

pub use traits::EthQuery;
pub use balance::{BalanceQuery, BalanceArgs};
pub use block::{BlockNumberQuery, BlockQuery, BlockArgs, BlockTransactionCountQuery, BlockTransactionCountArgs};
pub use ens::{EnsNameQuery, EnsAddressQuery, EnsAvatarQuery, EnsResolverQuery, EnsTextQuery, EnsTextArgs};
pub use gas::{GasPriceQuery, FeeHistoryQuery, FeeHistoryArgs, EstimateFeesPerGasQuery, EstimateGasQuery, EstimateGasArgs};
pub use contract::{ReadContractQuery, ReadContractRawQuery, ReadContractsRawQuery, ReadContractsArgs, BatchCallResult, MULTICALL3_ADDRESS};
pub use storage::{StorageAtQuery, StorageAtArgs, BytecodeQuery, BytecodeArgs, ProofQuery, ProofArgs};
pub use transaction::{TransactionQuery, TransactionReceiptQuery, TransactionCountQuery, TransactionCountArgs, TransactionConfirmationsQuery};
