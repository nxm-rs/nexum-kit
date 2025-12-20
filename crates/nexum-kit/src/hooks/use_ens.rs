use leptos::prelude::*;
use leptos::task::spawn_local;
use alloy::primitives::Address;
use alloy::providers::ProviderBuilder;
use alloy::ens::ProviderEnsExt;

/// Default mainnet RPC URL for ENS resolution.
/// ENS only works on mainnet, so we need a mainnet endpoint regardless of connected chain.
const DEFAULT_MAINNET_RPC: &str = "https://eth.llamarpc.com";

/// Create a mainnet provider for ENS lookups
fn create_mainnet_provider() -> impl alloy::providers::Provider {
    ProviderBuilder::new()
        .connect_http(DEFAULT_MAINNET_RPC.parse().unwrap())
}

/// Hook to resolve an Ethereum address to its ENS name (reverse resolution)
///
/// This hook performs ENS reverse resolution to find the primary ENS name
/// associated with an Ethereum address. It queries the ENS registry on
/// Ethereum mainnet using Alloy's `ProviderEnsExt::lookup_address`.
///
/// # Arguments
/// * `address` - Signal containing the address to resolve
///
/// # Returns
/// Signal containing the ENS name if available (e.g., "vitalik.eth")
///
/// # Example
/// ```rust,ignore
/// let state = account_state();
/// let ens_name = use_ens_name(state.address.into());
///
/// view! {
///     <Show when=move || ens_name.get().is_some()>
///         <span>{move || ens_name.get().unwrap()}</span>
///     </Show>
/// }
/// ```
pub fn use_ens_name(address: Signal<Option<Address>>) -> Signal<Option<String>> {
    let (ens_name, set_ens_name) = signal(None::<String>);
    let (is_loading, set_is_loading) = signal(false);
    let (last_address, set_last_address) = signal(None::<Address>);

    Effect::new(move |_| {
        let addr = address.get();

        // Clear if no address
        if addr.is_none() {
            set_ens_name.set(None);
            set_last_address.set(None);
            return;
        }

        let addr = addr.unwrap();

        // Skip if we already looked up this address
        if last_address.get_untracked() == Some(addr) {
            return;
        }

        // Don't start a new lookup if one is in progress
        if is_loading.get_untracked() {
            return;
        }

        set_is_loading.set(true);
        set_last_address.set(Some(addr));

        spawn_local(async move {
            let provider = create_mainnet_provider();

            match provider.lookup_address(&addr).await {
                Ok(name) => {
                    log::debug!("ENS reverse lookup for {:?}: {}", addr, name);
                    set_ens_name.set(Some(name));
                }
                Err(e) => {
                    log::debug!("ENS reverse lookup failed for {:?}: {:?}", addr, e);
                    set_ens_name.set(None);
                }
            }

            set_is_loading.set(false);
        });
    });

    ens_name.into()
}

/// Hook to resolve an ENS name to an Ethereum address (forward resolution)
///
/// This hook performs ENS forward resolution to find the Ethereum address
/// associated with an ENS name. It queries the ENS registry on Ethereum mainnet
/// using Alloy's `ProviderEnsExt::resolve_name`.
///
/// # Arguments
/// * `ens_name` - Signal containing the ENS name to resolve (e.g., "vitalik.eth")
///
/// # Returns
/// Signal containing the Ethereum address if available
///
/// # Example
/// ```rust,ignore
/// let (name, set_name) = signal(Some("vitalik.eth".to_string()));
/// let address = use_ens_address(name.into());
///
/// view! {
///     <Show when=move || address.get().is_some()>
///         <span>{move || format!("{:?}", address.get().unwrap())}</span>
///     </Show>
/// }
/// ```
pub fn use_ens_address(ens_name: Signal<Option<String>>) -> Signal<Option<Address>> {
    let (address, set_address) = signal(None::<Address>);
    let (is_loading, set_is_loading) = signal(false);
    let (last_name, set_last_name) = signal(None::<String>);

    Effect::new(move |_| {
        let name = ens_name.get();

        // Clear if no name
        if name.is_none() {
            set_address.set(None);
            set_last_name.set(None);
            return;
        }

        let name = name.unwrap();

        // Skip if empty or doesn't look like an ENS name
        if name.is_empty() || !name.contains('.') {
            set_address.set(None);
            return;
        }

        // Skip if we already looked up this name
        if last_name.get_untracked().as_ref() == Some(&name) {
            return;
        }

        // Don't start a new lookup if one is in progress
        if is_loading.get_untracked() {
            return;
        }

        set_is_loading.set(true);
        set_last_name.set(Some(name.clone()));

        spawn_local(async move {
            let provider = create_mainnet_provider();

            match provider.resolve_name(&name).await {
                Ok(addr) if addr != Address::ZERO => {
                    log::debug!("ENS forward lookup for {}: {:?}", name, addr);
                    set_address.set(Some(addr));
                }
                Ok(_) => {
                    // Zero address means no address record set
                    log::debug!("ENS forward lookup for {}: (no address set)", name);
                    set_address.set(None);
                }
                Err(e) => {
                    log::debug!("ENS forward lookup failed for {}: {:?}", name, e);
                    set_address.set(None);
                }
            }

            set_is_loading.set(false);
        });
    });

    address.into()
}

/// Hook to fetch an ENS avatar URL for an address
///
/// This hook fetches the avatar text record from ENS for a given address.
/// It first performs reverse resolution to get the ENS name, then queries
/// the avatar text record using Alloy's `ProviderEnsExt::lookup_txt`.
///
/// # Arguments
/// * `address` - Signal containing the address to get the avatar for
///
/// # Returns
/// Signal containing the avatar URL if available
///
/// # Note
/// The avatar URL may be:
/// - An HTTPS URL to an image
/// - An IPFS URL (ipfs://...)
/// - An NFT reference (eip155:1/erc721:0x.../tokenId)
///
/// This hook returns the raw URL; you may need to transform IPFS URLs
/// to use a gateway.
pub fn use_ens_avatar(address: Signal<Option<Address>>) -> Signal<Option<String>> {
    let (avatar_url, set_avatar_url) = signal(None::<String>);
    let (is_loading, set_is_loading) = signal(false);
    let (last_address, set_last_address) = signal(None::<Address>);

    Effect::new(move |_| {
        let addr = address.get();

        // Clear if no address
        if addr.is_none() {
            set_avatar_url.set(None);
            set_last_address.set(None);
            return;
        }

        let addr = addr.unwrap();

        // Skip if we already looked up this address
        if last_address.get_untracked() == Some(addr) {
            return;
        }

        // Don't start a new lookup if one is in progress
        if is_loading.get_untracked() {
            return;
        }

        set_is_loading.set(true);
        set_last_address.set(Some(addr));

        spawn_local(async move {
            let provider = create_mainnet_provider();

            // First get the ENS name via reverse lookup
            match provider.lookup_address(&addr).await {
                Ok(name) => {
                    // Then get the avatar text record
                    match provider.lookup_txt(&name, "avatar").await {
                        Ok(avatar) if !avatar.is_empty() => {
                            log::debug!("ENS avatar for {:?}: {}", addr, avatar);
                            set_avatar_url.set(Some(avatar));
                        }
                        Ok(_) => {
                            log::debug!("ENS avatar for {:?}: (empty)", addr);
                            set_avatar_url.set(None);
                        }
                        Err(e) => {
                            log::debug!("ENS avatar lookup failed for {:?}: {:?}", addr, e);
                            set_avatar_url.set(None);
                        }
                    }
                }
                Err(e) => {
                    log::debug!("ENS reverse lookup failed for avatar ({}): {:?}", addr, e);
                    set_avatar_url.set(None);
                }
            }

            set_is_loading.set(false);
        });
    });

    avatar_url.into()
}
