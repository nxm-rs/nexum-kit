//! Balance context function.

use alloy::primitives::{Address, U256};
use alloy::providers::Provider;
use leptos::prelude::*;

use crate::query::{query, EthQueryKey, LeptosQueryState, QueryError, QueryOptions};
use crate::state::account_state;

/// Get the balance for an address on the current chain.
///
/// This function uses the QueryCache for efficient caching and deduplication.
/// It returns a `QueryState<U256>` with reactive signals for data, loading state,
/// and errors.
///
/// # Arguments
///
/// * `address` - Address to fetch balance for. Can be a signal or static value.
///
/// # Returns
///
/// A `QueryState<U256>` with:
/// - `data` - The balance in wei (if available)
/// - `is_fetching` - Whether a fetch is in progress
/// - `is_stale` - Whether the data is stale (background refetch triggered)
/// - `error` - Any error that occurred
/// - `refetch()` - Method to manually trigger a refetch
///
/// # Example
///
/// ```rust,ignore
/// use nexum_kit::context::balance;
/// use nexum_kit::state::account_state;
/// use nexum_kit::utils::format::format_ether;
///
/// #[component]
/// fn Balance() -> impl IntoView {
///     let state = account_state();
///     let bal = balance(state.address);
///
///     view! {
///         <Show when=move || bal.is_loading()>
///             "Loading..."
///         </Show>
///         <Show when=move || bal.has_data()>
///             {move || bal.data.get().map(|b| format!("{} ETH", format_ether(b)))}
///         </Show>
///         <Show when=move || bal.error.get().is_some()>
///             "Failed to load balance"
///         </Show>
///     }
/// }
/// ```
///
/// # Caching
///
/// - **Stale time**: 15 seconds (background refetch after this)
/// - **Cache time**: 60 seconds (data expires after this)
/// - **Refetch on focus**: Enabled
///
/// The balance is keyed by `(chain_id, address)`, so switching chains or
/// addresses will fetch fresh data.
pub fn balance(address: Signal<Option<Address>>) -> LeptosQueryState<U256> {
    let address = address;
    let state = account_state();

    query(
        move || {
            let addr = address.get()?;
            let chain = state.chain.get()?;
            Some(EthQueryKey::Balance {
                chain_id: chain.id(),
                address: addr,
            })
        },
        move |key| {
            // Use get_untracked since we're inside a callback, not a reactive context.
            // The query will be re-run when the key changes (which depends on chain/address).
            let provider = state.provider.get_untracked();
            async move {
                let EthQueryKey::Balance { address, .. } = key else {
                    return Err(QueryError::InvalidKey);
                };
                let provider = provider.ok_or(QueryError::NotConnected)?;
                provider
                    .get_balance(address)
                    .await
                    .map_err(|e| QueryError::Rpc(e.to_string()))
            }
        },
        QueryOptions::volatile(),
    )
}

/// Get the balance for a specific address and chain.
///
/// This is a more explicit version of `balance()` that takes a chain ID directly
/// instead of using the current connected chain.
///
/// # Arguments
///
/// * `address` - Address to fetch balance for
/// * `chain_id` - Chain ID to query
/// * `rpc_url` - RPC URL for the chain
///
/// # Example
///
/// ```rust,ignore
/// use nexum_kit::context::balance_on_chain;
///
/// let bal = balance_on_chain(
///     address,
///     1, // mainnet
///     "https://eth.llamarpc.com",
/// );
/// ```
pub fn balance_on_chain(
    address: Signal<Option<Address>>,
    chain_id: u64,
    rpc_url: &'static str,
) -> LeptosQueryState<U256> {
    use alloy::providers::ProviderBuilder;

    let address = address;

    query(
        move || {
            let addr = address.get()?;
            Some(EthQueryKey::Balance {
                chain_id,
                address: addr,
            })
        },
        move |key| async move {
            let EthQueryKey::Balance { address, .. } = key else {
                return Err(QueryError::InvalidKey);
            };

            let provider = ProviderBuilder::new()
                .connect_http(rpc_url.parse().map_err(|e| {
                    QueryError::Rpc(format!("Invalid RPC URL: {}", e))
                })?);

            provider
                .get_balance(address)
                .await
                .map_err(|e| QueryError::Rpc(e.to_string()))
        },
        QueryOptions::volatile(),
    )
}
