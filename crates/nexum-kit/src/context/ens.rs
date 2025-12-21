//! ENS context functions.

use alloy::ens::ProviderEnsExt;
use alloy::primitives::Address;
use alloy::providers::ProviderBuilder;
use leptos::prelude::*;

use crate::query::{query, EthQueryKey, LeptosQueryState, QueryError, QueryOptions};

/// Default mainnet RPC URL for ENS resolution.
/// ENS only works on mainnet, so we need a mainnet endpoint regardless of connected chain.
const DEFAULT_MAINNET_RPC: &str = "https://eth.llamarpc.com";

/// Create a mainnet provider for ENS lookups.
fn create_mainnet_provider() -> impl alloy::providers::Provider {
    ProviderBuilder::new()
        .connect_http(DEFAULT_MAINNET_RPC.parse().unwrap())
}

/// Get the ENS name for an address (reverse resolution).
///
/// This function performs ENS reverse resolution to find the primary ENS name
/// associated with an Ethereum address. ENS resolution always happens on mainnet
/// regardless of the currently connected chain.
///
/// # Arguments
///
/// * `address` - Address to resolve ENS name for
///
/// # Returns
///
/// A `QueryState<String>` with the ENS name (e.g., "vitalik.eth")
///
/// # Example
///
/// ```rust,ignore
/// use nexum_kit::context::ens_name;
/// use nexum_kit::state::account_state;
///
/// #[component]
/// fn AccountName() -> impl IntoView {
///     let state = account_state();
///     let name = ens_name(state.address);
///
///     view! {
///         {move || name.data.get().unwrap_or_else(|| {
///             // Fallback to shortened address
///             state.address.get()
///                 .map(|a| format!("{}...{}", &a.to_string()[..6], &a.to_string()[38..]))
///                 .unwrap_or_default()
///         })}
///     }
/// }
/// ```
///
/// # Caching
///
/// - **Stale time**: 5 minutes (ENS names rarely change)
/// - **Cache time**: 1 hour
/// - **Refetch on focus**: Disabled
pub fn ens_name(address: Signal<Option<Address>>) -> LeptosQueryState<String> {
    let address = address;

    query(
        move || {
            let addr = address.get()?;
            Some(EthQueryKey::EnsName { address: addr })
        },
        move |key| async move {
            let EthQueryKey::EnsName { address } = key else {
                return Err(QueryError::InvalidKey);
            };

            let provider = create_mainnet_provider();
            provider
                .lookup_address(&address)
                .await
                .map_err(|e| QueryError::Rpc(e.to_string()))
        },
        QueryOptions::stable(),
    )
}

/// Get the Ethereum address for an ENS name (forward resolution).
///
/// This function performs ENS forward resolution to find the Ethereum address
/// associated with an ENS name. ENS resolution always happens on mainnet.
///
/// # Arguments
///
/// * `name` - ENS name to resolve (e.g., "vitalik.eth")
///
/// # Returns
///
/// A `QueryState<Address>` with the resolved address
///
/// # Example
///
/// ```rust,ignore
/// use nexum_kit::context::ens_address;
///
/// #[component]
/// fn EnsLookup() -> impl IntoView {
///     let (name, set_name) = signal(None::<String>);
///     let addr = ens_address(name);
///
///     view! {
///         <input
///             type="text"
///             placeholder="Enter ENS name..."
///             on:input=move |e| {
///                 let value = event_target_value(&e);
///                 set_name.set(if value.is_empty() { None } else { Some(value) });
///             }
///         />
///         <Show when=move || addr.is_loading()>
///             "Resolving..."
///         </Show>
///         <Show when=move || addr.has_data()>
///             {move || addr.data.get().map(|a| format!("{:?}", a))}
///         </Show>
///     }
/// }
/// ```
///
/// # Caching
///
/// - **Stale time**: 5 minutes
/// - **Cache time**: 1 hour
/// - **Refetch on focus**: Disabled
pub fn ens_address(name: Signal<Option<String>>) -> LeptosQueryState<Address> {
    let name = name;

    query(
        move || {
            let n = name.get()?;
            // Skip if empty or doesn't look like an ENS name
            if n.is_empty() || !n.contains('.') {
                return None;
            }
            Some(EthQueryKey::EnsAddress { name: n })
        },
        move |key| async move {
            let EthQueryKey::EnsAddress { name } = key else {
                return Err(QueryError::InvalidKey);
            };

            let provider = create_mainnet_provider();
            let addr = provider
                .resolve_name(&name)
                .await
                .map_err(|e| QueryError::Rpc(e.to_string()))?;

            // Zero address means no address record set
            if addr == Address::ZERO {
                return Err(QueryError::NotFound(format!(
                    "No address record for {}",
                    name
                )));
            }

            Ok(addr)
        },
        QueryOptions::stable(),
    )
}

/// Get the ENS avatar URL for an address.
///
/// This function fetches the avatar text record from ENS for a given address.
/// It first performs reverse resolution to get the ENS name, then queries
/// the avatar text record.
///
/// # Arguments
///
/// * `address` - Address to get the avatar for
///
/// # Returns
///
/// A `QueryState<String>` with the avatar URL
///
/// # Note
///
/// The avatar URL may be:
/// - An HTTPS URL to an image
/// - An IPFS URL (ipfs://...)
/// - An NFT reference (eip155:1/erc721:0x.../tokenId)
///
/// This function returns the raw URL; you may need to transform IPFS URLs
/// to use a gateway (e.g., `https://ipfs.io/ipfs/...`).
///
/// # Example
///
/// ```rust,ignore
/// use nexum_kit::context::ens_avatar;
/// use nexum_kit::state::account_state;
///
/// #[component]
/// fn Avatar() -> impl IntoView {
///     let state = account_state();
///     let avatar = ens_avatar(state.address);
///
///     view! {
///         <Show when=move || avatar.has_data()>
///             {move || avatar.data.get().map(|url| view! {
///                 <img src=url alt="Avatar" class="avatar" />
///             })}
///         </Show>
///         <Show when=move || !avatar.has_data() && !avatar.is_fetching.get()>
///             // Fallback avatar (e.g., jazzicon or blockie)
///             <div class="avatar-placeholder" />
///         </Show>
///     }
/// }
/// ```
///
/// # Caching
///
/// - **Stale time**: 10 minutes
/// - **Cache time**: 1 hour
/// - **Refetch on focus**: Disabled
pub fn ens_avatar(address: Signal<Option<Address>>) -> LeptosQueryState<String> {
    use std::time::Duration;

    let address = address;

    query(
        move || {
            let addr = address.get()?;
            Some(EthQueryKey::EnsAvatar { address: addr })
        },
        move |key| async move {
            let EthQueryKey::EnsAvatar { address } = key else {
                return Err(QueryError::InvalidKey);
            };

            let provider = create_mainnet_provider();

            // First get the ENS name via reverse lookup
            let name = provider
                .lookup_address(&address)
                .await
                .map_err(|e| QueryError::Rpc(e.to_string()))?;

            // Then get the avatar text record
            let avatar = provider
                .lookup_txt(&name, "avatar")
                .await
                .map_err(|e| QueryError::Rpc(e.to_string()))?;

            if avatar.is_empty() {
                return Err(QueryError::NotFound(format!(
                    "No avatar for {}",
                    name
                )));
            }

            Ok(avatar)
        },
        QueryOptions::stable()
            .with_stale_time(Duration::from_secs(600)) // 10 minutes
            .with_cache_time(Duration::from_secs(3600)), // 1 hour
    )
}
