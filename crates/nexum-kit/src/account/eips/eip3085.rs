//! EIP-3085: Wallet Add Ethereum Chain RPC Method
//!
//! Defines the `wallet_addEthereumChain` method for requesting that the
//! wallet adds a new chain configuration.
//!
//! See: https://eips.ethereum.org/EIPS/eip-3085

use std::borrow::Cow;

use alloy::providers::Provider;
use async_trait::async_trait;

use crate::account::connectors::Eip1193Connector;
use crate::config::{AccountError, ChainConfig};

/// Trait for adding chains via EIP-3085
#[async_trait(?Send)]
pub trait Eip3085AddChain: Eip1193Connector {
    /// Add a new chain (wallet_addEthereumChain)
    async fn add_chain(&self, chain: &ChainConfig) -> Result<(), AccountError> {
        let provider = self.provider();
        let params = serde_json::json!([chain.to_add_chain_params()]);

        provider
            .raw_request::<_, ()>(Cow::Borrowed("wallet_addEthereumChain"), params)
            .await
            .map_err(|e| AccountError::provider(format!("Failed to add chain: {:?}", e)))
    }
}

impl<T: Eip1193Connector + ?Sized> Eip3085AddChain for T {}
