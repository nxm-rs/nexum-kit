//! Framework-agnostic Ethereum data access library.
//!
//! Lattice-core provides the `LatticeAdapter` trait that bridges framework state
//! to alloy providers. It is intentionally minimal - most functionality comes
//! directly from alloy.
//!
//! # Architecture
//!
//! Applications implement `LatticeAdapter` to provide access to wallet state
//! and providers. Actions are pure async functions that use the adapter.
//!
//! # Example
//!
//! ```rust,ignore
//! use lattice_core::LatticeAdapter;
//! use alloy::providers::Provider;
//!
//! async fn get_balance<A: LatticeAdapter>(adapter: &A) -> Result<U256, A::Error> {
//!     let address = adapter.address().ok_or_else(|| /* error */)?;
//!     let provider = adapter.provider(None).ok_or_else(|| /* error */)?;
//!     provider.get_balance(address).await.map_err(Into::into)
//! }
//! ```

mod adapter;

pub use adapter::LatticeAdapter;

// Re-export alloy types that consumers will commonly need
pub use alloy::primitives::{Address, Bytes, U256, B256};
pub use alloy::providers::Provider;
pub use alloy_chains::Chain;
