//! EIP extensions for account connectors
//!
//! This module provides traits for various Ethereum Improvement Proposals (EIPs)
//! that account connectors may implement. Each EIP is in its own submodule with
//! traits that can be blanket-implemented.
//!
//! ## Available EIPs
//!
//! - **EIP-1193**: Ethereum Provider JavaScript API (base provider trait)
//! - **EIP-3085**: Wallet Add Ethereum Chain (`wallet_addEthereumChain`)
//! - **EIP-3326**: Wallet Switch Ethereum Chain (`wallet_switchEthereumChain`)

use async_trait::async_trait;

use crate::config::{AccountError, ChainConfig};

pub mod eip1193;
pub mod eip3085;
pub mod eip3326;

// EIP-1193: Base provider traits
pub use eip1193::{Eip1193Provider, Eip1193ProviderExt, Eip1193Events};

// EIP-3326: Chain switching
pub use eip3326::Eip3326SwitchChain;

// EIP-3085: Chain adding
pub use eip3085::Eip3085AddChain;

// ============================================================================
// Combined Traits (multiple EIPs)
// ============================================================================

/// Combined trait for switch-or-add chain functionality
///
/// Combines EIP-3326 (switch chain) and EIP-3085 (add chain) to provide
/// a convenience method that attempts to switch to a chain, and if it
/// fails because the chain is not configured, adds it first.
#[async_trait(?Send)]
pub trait SwitchOrAddChain: Eip3326SwitchChain + Eip3085AddChain {
    /// Switch to chain, adding it first if not present
    ///
    /// First attempts `wallet_switchEthereumChain` (EIP-3326). If that fails
    /// with a "chain not supported" error, calls `wallet_addEthereumChain`
    /// (EIP-3085) and then retries the switch.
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

// Blanket implementation for all types that implement both EIP-3326 and EIP-3085
impl<T: Eip3326SwitchChain + Eip3085AddChain + ?Sized> SwitchOrAddChain for T {}
