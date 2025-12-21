//! Adapter trait for lattice-core.
//!
//! The `LatticeAdapter` trait bridges application state to alloy providers.

use alloy::primitives::Address;
use alloy::providers::Provider;
use alloy_chains::Chain;

/// Core adapter trait for accessing wallet state and providers.
///
/// Implement this trait to integrate lattice with your application's
/// state management. The trait is minimal - it only provides access
/// to the connected account, chain, and provider.
///
/// All actual blockchain operations use alloy's `Provider` trait directly.
///
/// # Example
///
/// ```rust,ignore
/// use lattice_core::LatticeAdapter;
/// use alloy_chains::Chain;
///
/// #[derive(Clone)]
/// struct MyAdapter { /* ... */ }
///
/// impl LatticeAdapter for MyAdapter {
///     type Provider = RootProvider<Http<Client>>;
///
///     fn address(&self) -> Option<Address> {
///         self.state.address()
///     }
///
///     fn chain(&self) -> Option<Chain> {
///         self.state.chain()
///     }
///
///     fn provider(&self, chain_id: Option<u64>) -> Option<Self::Provider> {
///         self.get_provider_for_chain(chain_id)
///     }
/// }
/// ```
pub trait LatticeAdapter: Clone + Send + Sync + 'static {
    /// The provider type. Must implement alloy's `Provider` trait.
    type Provider: Provider;

    /// Get the currently connected address, if any.
    fn address(&self) -> Option<Address>;

    /// Get the currently connected chain, if any.
    fn chain(&self) -> Option<Chain>;

    /// Get a provider for the specified chain.
    ///
    /// - `chain_id: None` - Return provider for current chain
    /// - `chain_id: Some(id)` - Return provider for specific chain
    ///
    /// Returns `None` if no provider is available.
    fn provider(&self, chain_id: Option<u64>) -> Option<Self::Provider>;

    /// Check if a wallet is connected.
    #[inline]
    fn is_connected(&self) -> bool {
        self.address().is_some()
    }

    /// Get the current chain ID.
    #[inline]
    fn chain_id(&self) -> Option<u64> {
        self.chain().map(|c| c.id())
    }
}
