//! Query trait definition.

use lattice_query::{QueryError, QueryOptions};

use crate::EthQueryKey;

/// Trait for framework-agnostic Ethereum queries.
///
/// Implement this trait to define a new query type. The framework crate
/// provides the reactive `query()` function that uses these implementations.
#[cfg_attr(target_family = "wasm", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_family = "wasm"), async_trait::async_trait)]
pub trait EthQuery: Clone + Send + Sync + 'static {
    /// The output type of the query.
    type Output: Clone + Send + Sync + 'static;

    /// Arguments required for the query.
    type Args: Clone + Send + Sync + 'static;

    /// Generate the cache key for this query.
    fn key(&self, args: &Self::Args, chain_id: u64) -> EthQueryKey;

    /// Fetch the data from the provider.
    async fn fetch<P>(
        &self,
        args: Self::Args,
        provider: P,
    ) -> Result<Self::Output, QueryError>
    where
        P: crate::Provider + Clone + Send + Sync + 'static;

    /// Query options (stale time, cache time, etc.).
    fn options(&self) -> QueryOptions;
}
