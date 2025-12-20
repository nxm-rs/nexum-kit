//! EIP-3326: Wallet Switch Ethereum Chain RPC Method
//!
//! Defines the `wallet_switchEthereumChain` method for requesting that the
//! wallet switches to a different chain.
//!
//! See: https://eips.ethereum.org/EIPS/eip-3326

use async_trait::async_trait;

use super::eip1193::{request_void, format_chain_id, Eip1193Provider};
use crate::config::AccountError;

/// Trait for switching chains via EIP-3326
///
/// Provides the `wallet_switchEthereumChain` method. Has a blanket implementation
/// for all types that implement `Eip1193Provider`.
#[async_trait(?Send)]
pub trait Eip3326SwitchChain: Eip1193Provider {
    /// Request chain switch (wallet_switchEthereumChain)
    ///
    /// Requests that the wallet switches to the chain with the given ID.
    /// Returns an error if the chain is not configured in the wallet.
    async fn switch_chain(&self, chain_id: u64) -> Result<(), AccountError> {
        let provider = self.eip1193_provider()
            .ok_or(AccountError::NotConnected)?;

        let params = serde_json::json!([{
            "chainId": format_chain_id(chain_id)
        }]);

        request_void(&provider, "wallet_switchEthereumChain", params).await
    }
}

// Blanket implementation for all Eip1193Provider types
impl<T: Eip1193Provider + ?Sized> Eip3326SwitchChain for T {}
