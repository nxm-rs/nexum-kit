use leptos::prelude::*;
use leptos::callback::UnsyncCallback;
use crate::components::primitives::{Dialog, Text, BoxFontWeight};
use crate::state::modal::{use_modal_state, ModalType};
use lattice_leptos::{lattice_state, try_auth_context, AuthenticationStatus};
use lattice_core::{setup_eip6963_discovery, Eip6963Connector, EIP6963Provider, EIP6963ProviderInfo};
use wasm_bindgen_futures::spawn_local;
use std::sync::Arc;
use send_wrapper::SendWrapper;

/// Props for the ConnectModal footer
#[derive(Clone)]
pub struct ConnectModalFooter {
    /// Text to display (e.g., "New to Ethereum wallets?")
    pub text: String,
    /// Link text (e.g., "Learn More")
    pub link_text: String,
    /// Link URL
    pub link_url: String,
}

impl Default for ConnectModalFooter {
    fn default() -> Self {
        Self {
            text: "New to Ethereum wallets?".to_string(),
            link_text: "Learn More".to_string(),
            link_url: "https://learn.rainbow.me/understanding-web3".to_string(),
        }
    }
}

#[component]
pub fn ConnectModal(
    /// Optional footer configuration. If None, no footer is shown.
    #[prop(optional)] footer: Option<ConnectModalFooter>,
) -> impl IntoView {
    let modal_state = use_modal_state();
    let state = lattice_state();

    let is_open = modal_state.is_open(ModalType::Connect);
    let on_close = UnsyncCallback::new(move |_| modal_state.close());

    // Store provider info in signal (reactive) and full providers separately
    // Use SendWrapper to make Vec<EIP6963Provider> Send+Sync for Leptos (WASM is single-threaded)
    let discovered_wallet_infos = RwSignal::new(Vec::<EIP6963ProviderInfo>::new());
    let discovered_providers = StoredValue::new(SendWrapper::new(Vec::<EIP6963Provider>::new()));

    // Close modal when SIWE auth completes successfully
    if let Some(auth_ctx) = try_auth_context() {
        let modal_state_for_auth = modal_state.clone();
        Effect::new(move |prev_status: Option<AuthenticationStatus>| {
            let current = auth_ctx.status.get();

            // If we just transitioned to Authenticated, close the modal
            if current == AuthenticationStatus::Authenticated {
                if let Some(prev) = prev_status {
                    if prev != AuthenticationStatus::Authenticated {
                        tracing::info!(target: "nexum_kit::modal", "SIWE auth complete, closing modal");
                        modal_state_for_auth.close();
                    }
                }
            }

            current
        });
    }

    // Setup EIP-6963 discovery when component mounts
    let discovery_setup = StoredValue::new(false);

    Effect::new(move |_| {
        if discovery_setup.get_value() {
            return;
        }
        discovery_setup.set_value(true);

        tracing::info!(target: "nexum_kit::modal", "setting up EIP-6963 wallet discovery");

        setup_eip6963_discovery(move |provider| {
            tracing::info!(target: "nexum_kit::modal", name = %provider.info.name, "discovered wallet");
            let uuid = provider.info.uuid.clone();
            let info = provider.info.clone();

            // Check if already exists and add if not
            discovered_providers.update_value(|providers: &mut SendWrapper<Vec<EIP6963Provider>>| {
                if !providers.iter().any(|p| p.info.uuid == uuid) {
                    providers.push(provider);

                    // Update reactive signal with just the info
                    discovered_wallet_infos.update(|infos| {
                        infos.push(info);
                    });
                }
            });
        });
    });

    view! {
        <Dialog open=is_open on_close=on_close padding="0px">
            // CSS for wallet buttons
            <style>{"
                .nk-wallet-btn { position: relative; }
                .nk-wallet-btn:not(:disabled):hover { background: var(--nk-colors-menuItemBackground) !important; }
                .nk-wallet-btn:not(:disabled):active { transform: scale(0.95); }
                .nk-wallet-btn:not(:disabled):active::after {
                    bottom: -1px;
                    content: '';
                    display: block;
                    left: -1px;
                    position: absolute;
                    right: -1px;
                    top: -1px;
                    transform: scale(1.0526);
                }
                .nk-learn-more { position: relative; }
                .nk-learn-more:hover { transform: scale(1.025); }
                .nk-learn-more:active { transform: scale(0.95); }
                .nk-learn-more:active::after {
                    bottom: -1px;
                    content: '';
                    display: block;
                    left: -1px;
                    position: absolute;
                    right: -1px;
                    top: -1px;
                    transform: scale(1.0789);
                }
            "}</style>

            // Main container
            <div style="display: flex; flex-direction: column;">
                // Header - CENTERED title matching RainbowKit
                <div style="
                    display: flex;
                    justify-content: center;
                    padding: 16px;
                    padding-bottom: 8px;
                ">
                    <Text
                        as_element="h1"
                        size="18px"
                        font_weight=BoxFontWeight::Heavy
                        color="modalText"
                        additional_style="text-align: center;"
                    >
                        "Connect a Wallet"
                    </Text>
                </div>

                // Wallet list with scroll - max-height 454px matching RainbowKit
                <div style="
                    max-height: 454px;
                    overflow-y: auto;
                    padding: 0 16px 18px 16px;
                    scrollbar-width: none;
                    -ms-overflow-style: none;
                ">
                    // "Installed" group header (shown when wallets detected)
                    <Show when=move || !discovered_wallet_infos.get().is_empty()>
                        <div style="margin-bottom: 8px; margin-top: 8px; margin-left: 6px; margin-right: 6px;">
                            <Text
                                as_element="span"
                                size="14px"
                                font_weight=BoxFontWeight::Bold
                                color="accentColor"
                            >
                                "Installed"
                            </Text>
                        </div>
                    </Show>

                    // Wallet buttons
                    <div style="display: flex; flex-direction: column; gap: 4px;">
                        <For
                            each=move || discovered_wallet_infos.get()
                            key=|wallet_info| wallet_info.uuid.clone()
                            children={
                                let state = state.clone();
                                let modal_state = modal_state.clone();
                                move |wallet_info: EIP6963ProviderInfo| {
                                    let wallet_uuid = wallet_info.uuid.clone();
                                    let wallet_name = wallet_info.name.clone();
                                    let wallet_icon = wallet_info.icon.clone();

                                    // Clone state for different closures
                                    let state_for_connect = state.clone();
                                    let state_for_disabled = state.clone();
                                    let modal_state_clone = modal_state.clone();

                                    // Get auth context if available (outside spawn_local)
                                    let auth_context = try_auth_context();

                                    let handle_click = {
                                        let wallet_name = wallet_name.clone();
                                        let wallet_uuid = wallet_uuid.clone();
                                        move |_| {
                                            let wallet_name = wallet_name.clone();

                                            // Look up the full provider by UUID
                                            let provider_opt = discovered_providers.with_value(|providers: &SendWrapper<Vec<EIP6963Provider>>| {
                                                providers.iter().find(|p| p.info.uuid == wallet_uuid).cloned()
                                            });

                                            let Some(provider) = provider_opt else {
                                                tracing::error!(target: "nexum_kit::modal", %wallet_name, "provider not found");
                                                return;
                                            };

                                            let connector = Arc::new(Eip6963Connector::new(provider));
                                            let state = state_for_connect.clone();
                                            let modal_state = modal_state_clone.clone();
                                            let auth = auth_context.clone();
                                            spawn_local(async move {
                                                tracing::info!(target: "nexum_kit::modal", %wallet_name, "connecting via EIP-6963");
                                                // RPC URL and storage are configured on LatticeState during initialization
                                                match state.connect(connector).await {
                                                    Ok(_) => {
                                                        tracing::info!(target: "nexum_kit::modal", %wallet_name, "connected successfully");

                                                        // Check if SIWE authentication is enabled
                                                        if let Some(ref auth_ctx) = auth {
                                                            if auth_ctx.is_enabled() && auth_ctx.status() != AuthenticationStatus::Authenticated {
                                                                tracing::info!(target: "nexum_kit::modal", "starting SIWE authentication");
                                                                auth_ctx.sign_in();
                                                                // Don't close modal yet - will close when auth completes
                                                                return;
                                                            }
                                                        }

                                                        modal_state.close();
                                                    }
                                                    Err(e) => {
                                                        tracing::error!(target: "nexum_kit::modal", error = ?e, "connection failed");
                                                    }
                                                }
                                            });
                                        }
                                    };

                                    view! {
                                        <button
                                            class="nk-wallet-btn"
                                            style="
                                                display: flex;
                                                align-items: center;
                                                gap: 4px;
                                                width: 100%;
                                                padding: 6px;
                                                background: transparent;
                                                border: none;
                                                border-radius: var(--nk-radii-menuButton);
                                                transition: transform 0.125s ease, background 0.125s ease;
                                                font-family: var(--nk-fonts-body);
                                                font-size: 16px;
                                                font-weight: 700;
                                                color: var(--nk-colors-modalText);
                                                text-align: left;
                                                cursor: pointer;
                                            "
                                            disabled=move || state_for_disabled.is_connecting()
                                            on:click=move |ev| handle_click(ev)
                                        >
                                            <div style="
                                                display: flex;
                                                align-items: center;
                                                flex-direction: row;
                                                justify-content: space-between;
                                                width: 100%;
                                            ">
                                                // Left side: icon + name
                                                <div style="
                                                    display: flex;
                                                    align-items: center;
                                                    flex-direction: row;
                                                    gap: 4px;
                                                    height: 28px;
                                                ">
                                                    // Wallet icon (28px)
                                                    <div style="height: 100%; margin-right: 8px;">
                                                        <img
                                                            src=wallet_icon.clone()
                                                            alt=format!("{} icon", wallet_name.clone())
                                                            style="width: 28px; height: 28px; border-radius: 6px; object-fit: contain;"
                                                        />
                                                    </div>
                                                    <div>{wallet_name.clone()}</div>
                                                </div>
                                            </div>
                                        </button>
                                    }
                                }
                            }
                        />
                    </div>

                    // Fallback: Show message if no wallets discovered
                    <Show when=move || discovered_wallet_infos.get().is_empty()>
                        <div style="text-align: center; padding: 32px;">
                            <Text
                                as_element="p"
                                size="14px"
                                color="modalTextSecondary"
                            >
                                "No wallets detected. Please install a Web3 wallet."
                            </Text>
                        </div>
                    </Show>
                </div>

                // Optional Footer - full-width divider + text/link
                {
                    let footer_clone = footer.clone();
                    move || {
                        footer_clone.clone().map(|f| {
                            view! {
                                // Full-width divider (no margin, extends to edges)
                                <div style="background: var(--nk-colors-generalBorder); height: 1px;"></div>
                                <div style="
                                    display: flex;
                                    align-items: center;
                                    justify-content: space-between;
                                    padding: 16px 24px;
                                ">
                                    <div style="padding: 4px 0;">
                                        <Text
                                            as_element="span"
                                            size="14px"
                                            font_weight=BoxFontWeight::Medium
                                            color="modalTextSecondary"
                                        >
                                            {f.text.clone()}
                                        </Text>
                                    </div>
                                    <div style="
                                        display: flex;
                                        align-items: center;
                                        flex-direction: row;
                                        gap: 4px;
                                        justify-content: center;
                                    ">
                                        <a
                                            class="nk-learn-more"
                                            href=f.link_url.clone()
                                            target="_blank"
                                            rel="noopener noreferrer"
                                            style="
                                                padding: 4px 0;
                                                cursor: pointer;
                                                transition: transform 0.125s ease;
                                                text-decoration: none;
                                                will-change: transform;
                                            "
                                        >
                                            <Text
                                                as_element="span"
                                                size="14px"
                                                font_weight=BoxFontWeight::Bold
                                                color="accentColor"
                                            >
                                                {f.link_text.clone()}
                                            </Text>
                                        </a>
                                    </div>
                                </div>
                            }
                        })
                    }
                }
            </div>
        </Dialog>
    }
}
