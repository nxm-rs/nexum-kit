//! EIP-3326: Wallet Switch Ethereum Chain RPC Method
//!
//! Defines the `wallet_switchEthereumChain` method for requesting that the
//! wallet switches to a different chain.
//!
//! See: https://eips.ethereum.org/EIPS/eip-3326

use std::borrow::Cow;

use alloy::providers::Provider;
use async_trait::async_trait;

use super::super::Eip1193Connector;
use crate::LatticeError;

/// Trait for switching chains via EIP-3326
#[async_trait(?Send)]
pub trait Eip3326SwitchChain: Eip1193Connector {
    /// Request chain switch (wallet_switchEthereumChain)
    async fn switch_chain(&self, chain_id: u64) -> Result<(), LatticeError> {
        let provider = self.provider();
        let params = serde_json::json!([{
            "chainId": format!("0x{chain_id:x}")
        }]);

        provider
            .raw_request::<_, ()>(Cow::Borrowed("wallet_switchEthereumChain"), params)
            .await
            .map_err(|e| LatticeError::provider(format!("Failed to switch chain: {:?}", e)))
    }
}

impl<T: Eip1193Connector + ?Sized> Eip3326SwitchChain for T {}
