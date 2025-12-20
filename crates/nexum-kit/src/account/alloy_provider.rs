//! Alloy integration trait for account connectors

use alloy::network::Ethereum;
use alloy::providers::RootProvider;
use alloy_eip1193::WalletLayer;
use std::fmt::Debug;

/// Trait for types that can produce Alloy-compatible provider types.
///
/// This is a supertrait of [`AccountConnector`](super::AccountConnector).
pub trait IntoAlloyProvider: Debug + Send + Sync {
    /// Create a [`RootProvider<Ethereum>`] for blockchain operations.
    fn provider(&self) -> RootProvider<Ethereum>;

    /// Create a [`WalletLayer`] for use with `ProviderBuilder`.
    fn wallet_layer(&self) -> WalletLayer;
}
