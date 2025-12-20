//! EIP-3085: Wallet Add Ethereum Chain RPC Method
//!
//! Defines the `wallet_addEthereumChain` method for requesting that the
//! wallet adds a new chain configuration.
//!
//! See: https://eips.ethereum.org/EIPS/eip-3085

use async_trait::async_trait;

use super::eip1193::{request_void, Eip1193Provider};
use crate::config::{AccountError, ChainConfig};

/// Trait for adding chains via EIP-3085
///
/// Provides the `wallet_addEthereumChain` method. Has a blanket implementation
/// for all types that implement `Eip1193Provider`.
#[async_trait(?Send)]
pub trait Eip3085AddChain: Eip1193Provider {
    /// Add a new chain (wallet_addEthereumChain)
    ///
    /// Requests that the wallet adds the specified chain configuration.
    /// The wallet may prompt the user for approval.
    async fn add_chain(&self, chain: &ChainConfig) -> Result<(), AccountError> {
        let provider = self.eip1193_provider()
            .ok_or(AccountError::NotConnected)?;

        let params = serde_json::json!([chain.to_add_chain_params()]);

        request_void(&provider, "wallet_addEthereumChain", params).await
    }
}

// Blanket implementation for all Eip1193Provider types
impl<T: Eip1193Provider + ?Sized> Eip3085AddChain for T {}
