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
pub mod contract;
mod transaction;

pub use traits::EthQuery;
pub use balance::BalanceQuery;
pub use block::{BlockNumberQuery, GasPriceQuery, TransactionCountQuery};
pub use ens::{EnsNameQuery, EnsAddressQuery, EnsAvatarQuery};
pub use contract::{ReadContractQuery, ReadContractRawQuery};
pub use transaction::{TransactionQuery, TransactionReceiptQuery};
