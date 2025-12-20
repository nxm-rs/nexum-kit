//! EIP extensions for account connectors
//!
//! This module provides traits for various Ethereum Improvement Proposals (EIPs)
//! that account connectors may implement.
//!
//! ## Available EIPs
//!
//! - **EIP-3085**: Wallet Add Ethereum Chain (`wallet_addEthereumChain`)
//! - **EIP-3326**: Wallet Switch Ethereum Chain (`wallet_switchEthereumChain`)

use async_trait::async_trait;

use crate::account::connectors::Eip1193Connector;
use crate::config::{AccountError, ChainConfig};

pub mod eip3085;
pub mod eip3326;

pub use eip3085::Eip3085AddChain;
pub use eip3326::Eip3326SwitchChain;

/// Combined trait for switch-or-add chain functionality
///
/// Combines EIP-3326 (switch chain) and EIP-3085 (add chain) to provide
/// a convenience method that attempts to switch to a chain, and if it
/// fails because the chain is not configured, adds it first.
#[async_trait(?Send)]
pub trait SwitchOrAddChain: Eip3326SwitchChain + Eip3085AddChain {
    /// Switch to chain, adding it first if not present
    async fn switch_or_add_chain(&self, chain: &ChainConfig) -> Result<(), AccountError> {
        match self.switch_chain(chain.id()).await {
            Ok(()) => Ok(()),
            Err(AccountError::ChainNotSupported { .. }) => {
                self.add_chain(chain).await?;
                self.switch_chain(chain.id()).await
            }
            Err(e) => Err(e),
        }
    }
}

impl<T: Eip1193Connector + ?Sized> SwitchOrAddChain for T {}
