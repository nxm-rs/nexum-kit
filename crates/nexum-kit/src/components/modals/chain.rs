use leptos::prelude::*;
use leptos::callback::{Callback, UnsyncCallback};
use leptos::task::spawn_local;
use crate::components::primitives::{Dialog, Text, BoxFontWeight};
use crate::state::modal::{use_modal_state, ModalType};
use crate::state::connection::use_connection_state;
use crate::hooks::use_wallet;
use crate::provider::Eip1193Transport;
use alloy_chains::NamedChain;

/// Chain metadata with pretty names and icon URLs
/// Based on https://github.com/ethereum-lists/chains
struct ChainInfo {
    name: &'static str,
    symbol: &'static str,
    icon_url: Option<&'static str>,
    color: &'static str,
}

/// Get chain info for a chain ID with pretty display names
/// Icon URLs use the chainid.network CDN which hosts ethereum-lists/chains icons
fn get_chain_info(chain_id: u64) -> ChainInfo {
    match chain_id {
        // Ethereum
        1 => ChainInfo {
            name: "Ethereum",
            symbol: "ETH",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_ethereum.jpg"),
            color: "#627EEA",
        },
        // Sepolia
        11155111 => ChainInfo {
            name: "Sepolia",
            symbol: "ETH",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_ethereum.jpg"),
            color: "#CFB5F0",
        },
        // Goerli
        5 => ChainInfo {
            name: "Goerli",
            symbol: "ETH",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_ethereum.jpg"),
            color: "#F6C343",
        },
        // Holesky
        17000 => ChainInfo {
            name: "Holesky",
            symbol: "ETH",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_ethereum.jpg"),
            color: "#9B8FF6",
        },
        // Polygon
        137 => ChainInfo {
            name: "Polygon",
            symbol: "MATIC",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_polygon.jpg"),
            color: "#8247E5",
        },
        // Polygon Amoy (testnet)
        80002 => ChainInfo {
            name: "Polygon Amoy",
            symbol: "MATIC",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_polygon.jpg"),
            color: "#8247E5",
        },
        // Arbitrum One
        42161 => ChainInfo {
            name: "Arbitrum One",
            symbol: "ETH",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_arbitrum.jpg"),
            color: "#28A0F0",
        },
        // Arbitrum Sepolia
        421614 => ChainInfo {
            name: "Arbitrum Sepolia",
            symbol: "ETH",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_arbitrum.jpg"),
            color: "#28A0F0",
        },
        // Arbitrum Nova
        42170 => ChainInfo {
            name: "Arbitrum Nova",
            symbol: "ETH",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_arbitrum.jpg"),
            color: "#E57310",
        },
        // Optimism
        10 => ChainInfo {
            name: "OP Mainnet",
            symbol: "ETH",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_optimism.jpg"),
            color: "#FF0420",
        },
        // Optimism Sepolia
        11155420 => ChainInfo {
            name: "OP Sepolia",
            symbol: "ETH",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_optimism.jpg"),
            color: "#FF0420",
        },
        // Base
        8453 => ChainInfo {
            name: "Base",
            symbol: "ETH",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_base.jpg"),
            color: "#0052FF",
        },
        // Base Sepolia
        84532 => ChainInfo {
            name: "Base Sepolia",
            symbol: "ETH",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_base.jpg"),
            color: "#0052FF",
        },
        // Gnosis (formerly xDai)
        100 => ChainInfo {
            name: "Gnosis",
            symbol: "xDAI",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_xdai.jpg"),
            color: "#04795B",
        },
        // Gnosis Chiado (testnet)
        10200 => ChainInfo {
            name: "Gnosis Chiado",
            symbol: "xDAI",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_xdai.jpg"),
            color: "#04795B",
        },
        // Avalanche C-Chain
        43114 => ChainInfo {
            name: "Avalanche",
            symbol: "AVAX",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_avalanche.jpg"),
            color: "#E84142",
        },
        // Avalanche Fuji (testnet)
        43113 => ChainInfo {
            name: "Avalanche Fuji",
            symbol: "AVAX",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_avalanche.jpg"),
            color: "#E84142",
        },
        // BNB Smart Chain
        56 => ChainInfo {
            name: "BNB Smart Chain",
            symbol: "BNB",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_binance.jpg"),
            color: "#F0B90B",
        },
        // BNB Testnet
        97 => ChainInfo {
            name: "BNB Testnet",
            symbol: "tBNB",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_binance.jpg"),
            color: "#F0B90B",
        },
        // Fantom
        250 => ChainInfo {
            name: "Fantom",
            symbol: "FTM",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_fantom.jpg"),
            color: "#1969FF",
        },
        // zkSync Era
        324 => ChainInfo {
            name: "zkSync Era",
            symbol: "ETH",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_zksync.jpg"),
            color: "#8C8DFC",
        },
        // Linea
        59144 => ChainInfo {
            name: "Linea",
            symbol: "ETH",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_linea.jpg"),
            color: "#121212",
        },
        // Scroll
        534352 => ChainInfo {
            name: "Scroll",
            symbol: "ETH",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_scroll.jpg"),
            color: "#FFEEDA",
        },
        // Zora
        7777777 => ChainInfo {
            name: "Zora",
            symbol: "ETH",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_zora.jpg"),
            color: "#000000",
        },
        // Blast
        81457 => ChainInfo {
            name: "Blast",
            symbol: "ETH",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_blast.jpg"),
            color: "#FCFC03",
        },
        // Celo
        42220 => ChainInfo {
            name: "Celo",
            symbol: "CELO",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_celo.jpg"),
            color: "#35D07F",
        },
        // Mantle
        5000 => ChainInfo {
            name: "Mantle",
            symbol: "MNT",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_mantle.jpg"),
            color: "#000000",
        },
        // Aurora
        1313161554 => ChainInfo {
            name: "Aurora",
            symbol: "ETH",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_aurora.jpg"),
            color: "#70D44B",
        },
        // Moonbeam
        1284 => ChainInfo {
            name: "Moonbeam",
            symbol: "GLMR",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_moonbeam.jpg"),
            color: "#53CBC9",
        },
        // Moonriver
        1285 => ChainInfo {
            name: "Moonriver",
            symbol: "MOVR",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_moonriver.jpg"),
            color: "#F2B705",
        },
        // Cronos
        25 => ChainInfo {
            name: "Cronos",
            symbol: "CRO",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_cronos.jpg"),
            color: "#002D74",
        },
        // Fallback: use alloy_chains data
        _ => {
            let (name, symbol) = match NamedChain::try_from(chain_id) {
                Ok(chain) => {
                    let name = chain.as_str();
                    // Convert kebab-case to Title Case
                    let pretty_name = name
                        .split('-')
                        .map(|word| {
                            let mut chars = word.chars();
                            match chars.next() {
                                Some(first) => first.to_uppercase().chain(chars).collect::<String>(),
                                None => String::new(),
                            }
                        })
                        .collect::<Vec<_>>()
                        .join(" ");
                    let symbol = chain
                        .native_currency_symbol()
                        .unwrap_or("ETH");
                    (pretty_name, symbol.to_string())
                }
                Err(_) => (format!("Chain {}", chain_id), "ETH".to_string()),
            };
            ChainInfo {
                name: Box::leak(name.into_boxed_str()),
                symbol: Box::leak(symbol.into_boxed_str()),
                icon_url: None,
                color: "#627EEA", // Default to Ethereum blue
            }
        }
    }
}

/// Check if chain is a testnet
fn is_testnet(chain_id: u64) -> bool {
    match NamedChain::try_from(chain_id) {
        Ok(chain) => {
            let c: NamedChain = chain;
            c.is_testnet()
        }
        Err(_) => false,
    }
}

/// ChainModal component for switching between blockchain networks
///
/// Displays a list of available chains based on the configured transports
/// and allows the user to switch networks via the wallet.
///
/// Features:
/// - Shows all configured chains with names and symbols
/// - Highlights currently connected chain
/// - Shows pending state ("Confirm in wallet") during switch
/// - Detects wrong/unsupported network and shows warning
/// - Provides disconnect option when on unsupported network
#[component]
pub fn ChainModal() -> impl IntoView {
    let modal_state = use_modal_state();
    let connection_state = use_connection_state();
    let wallet = use_wallet();

    let is_open = modal_state.is_open(ModalType::Chain);
    let on_close = UnsyncCallback::new(move |_: ()| modal_state.close());

    // Get available chains from connection state transports
    let available_chains = StoredValue::new(
        connection_state.transports.keys().cloned().collect::<Vec<_>>()
    );

    // Signal for tracking which chain is being switched to (pending state)
    let (pending_chain_id, set_pending_chain_id) = signal(None::<u64>);

    // Check if current chain is supported (in our configured chains)
    let is_chain_supported = move || {
        match wallet.chain_id.get() {
            Some(current_id) => available_chains.get_value().contains(&current_id),
            None => true, // No chain = not connected, so not "unsupported"
        }
    };

    // Handler for disconnect
    let handle_disconnect = {
        let connection_state = connection_state.clone();
        let modal_state = modal_state;
        Callback::new(move |_: web_sys::MouseEvent| {
            let connection_state = connection_state.clone();
            spawn_local(async move {
                let _ = connection_state.disconnect().await;
            });
            modal_state.close();
        })
    };

    view! {
        <Dialog open=is_open on_close=on_close>
            // Header matching RainbowKit: flex row with title and close button space
            <div style="display: flex; flex-direction: column; gap: 14px;">
                <div style="display: flex; flex-direction: row; justify-content: space-between;">
                    <div style="padding-bottom: 0; padding-left: 8px; padding-top: 4px;">
                        <Text
                            as_element="h1"
                            size="18px"
                            font_weight=BoxFontWeight::Heavy
                            color="modalText"
                        >
                            "Switch Network"
                        </Text>
                    </div>
                    // Close button handled by Dialog
                </div>

            // Wrong network message - matches RainbowKit: simple text, no border/background
            <Show when=move || wallet.is_connected.get() && !is_chain_supported()>
                <div style="margin: 0 8px 14px 8px; text-align: left;">
                    <Text as_element="p" size="14px" color="modalTextSecondary" font_weight=BoxFontWeight::Medium>
                        "Wrong network"
                    </Text>
                </div>
            </Show>

            // Chain list - matches RainbowKit: 456px max-height, hidden scrollbar on mobile
            <style>{"
                .nk-chain-list { scrollbar-width: none; -ms-overflow-style: none; }
                .nk-chain-list::-webkit-scrollbar { display: none; }
                .nk-chain-btn:not(:disabled):hover { background: var(--nk-colors-menuItemBackground) !important; }
                .nk-chain-btn:not(:disabled):active { transform: scale(0.95); }
            "}</style>
            <div class="nk-chain-list" style="
                display: flex;
                flex-direction: column;
                gap: 4px;
                max-height: 456px;
                overflow-y: auto;
                overflow-x: hidden;
                padding: 8px;
                padding-bottom: 16px;
                margin: -8px;
                margin-bottom: -16px;
            ">
                <For
                    each=move || available_chains.get_value()
                    key=|chain_id| *chain_id
                    children=move |chain_id: u64| {
                        let chain_info = get_chain_info(chain_id);
                        let chain_name = chain_info.name;
                        let chain_symbol = chain_info.symbol;
                        let chain_icon = chain_info.icon_url;
                        let chain_color = chain_info.color;
                        let _is_test = is_testnet(chain_id);
                        let current_chain_id = wallet.chain_id;

                        let is_current = move || current_chain_id.get() == Some(chain_id);
                        let is_pending = move || pending_chain_id.get() == Some(chain_id);

                        let handle_click = {
                            let modal_state = modal_state;
                            let set_pending_chain_id = set_pending_chain_id;

                            // RainbowKit behavior: on error/rejection, just clear pending and close modal
                            // No error message displayed to user
                            Callback::new(move |_: web_sys::MouseEvent| {
                                // Don't switch if already on this chain or another switch is pending
                                if is_current() || pending_chain_id.get().is_some() {
                                    return;
                                }

                                set_pending_chain_id.set(Some(chain_id));

                                spawn_local(async move {
                                    match Eip1193Transport::get_ethereum() {
                                        Ok(ethereum) => {
                                            let transport = Eip1193Transport::new(ethereum);

                                            #[derive(serde::Serialize)]
                                            struct ChainIdParam {
                                                #[serde(rename = "chainId")]
                                                chain_id: String,
                                            }

                                            let switch_params = vec![ChainIdParam {
                                                chain_id: format!("0x{:x}", chain_id),
                                            }];

                                            match transport.request::<_, ()>("wallet_switchEthereumChain", switch_params).await {
                                                Ok(_) => {
                                                    log::info!("Successfully switched to chain {}", chain_id);
                                                }
                                                Err(e) => {
                                                    // Just log error, don't show to user (matches RainbowKit)
                                                    log::debug!("Chain switch cancelled or failed: {} (code: {})", e, e.code());
                                                }
                                            }
                                        }
                                        Err(e) => {
                                            log::error!("Failed to get ethereum provider: {:?}", e);
                                        }
                                    }

                                    // Always clear pending and close modal (matches RainbowKit onSettled)
                                    set_pending_chain_id.set(None);
                                    modal_state.close();
                                });
                            })
                        };

                        view! {
                            <button
                                class="nk-chain-btn"
                                style=move || {
                                    // Base style matching RainbowKit MenuButton
                                    // Padding: 6px desktop, 8px mobile (using 6px as default)
                                    let base = "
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
                                    ";

                                    if is_current() {
                                        // Selected chain - accent background with border
                                        format!("{}
                                            background: var(--nk-colors-accentColor);
                                            color: var(--nk-colors-accentColorForeground);
                                            box-shadow: var(--nk-shadows-selectedOption);
                                            border: 1px solid var(--nk-colors-selectedOptionBorder);
                                        ", base)
                                    } else if is_pending() {
                                        // Pending state - no dim, just waiting
                                        base.to_string()
                                    } else if pending_chain_id.get().is_some() {
                                        // Another chain is pending, disable this one
                                        base.to_string()
                                    } else {
                                        // Default - hover shows background via CSS class
                                        format!("{} cursor: pointer;", base)
                                    }
                                }
                                disabled=move || pending_chain_id.get().is_some() || is_current()
                                on:click=move |ev| handle_click.run(ev)
                            >
                                // Inner box matching RainbowKit MenuButton structure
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
                                        // Chain icon - 28px (desktop size per RainbowKit)
                                        {match chain_icon {
                                            Some(icon_url) => view! {
                                                <div style="height: 100%; margin-right: 8px;">
                                                    <img
                                                        src=icon_url
                                                        alt=chain_name
                                                        style=format!(
                                                            "width: 28px; height: 28px; border-radius: 9999px; background: {}; object-fit: cover;",
                                                            chain_color
                                                        )
                                                    />
                                                </div>
                                            }.into_any(),
                                            None => view! {
                                                <div style=format!(
                                                    "width: 28px; height: 28px; border-radius: 9999px; background: {}; display: flex; align-items: center; justify-content: center; font-size: 12px; font-weight: bold; color: white; margin-right: 8px;",
                                                    chain_color
                                                )>
                                                    {chain_symbol.chars().next().unwrap_or('E').to_string()}
                                                </div>
                                            }.into_any(),
                                        }}
                                        <div>{chain_name}</div>
                                    </div>

                                    // Right side: status indicator
                                    {move || {
                                        if is_current() {
                                            // Connected state - matches RainbowKit exactly
                                            view! {
                                                <div style="display: flex; align-items: center; flex-direction: row; margin-right: 6px;">
                                                    <span style="
                                                        font-size: 14px;
                                                        font-weight: 500;
                                                        color: var(--nk-colors-accentColorForeground);
                                                    ">
                                                        "Connected"
                                                    </span>
                                                    <div style="
                                                        width: 8px;
                                                        height: 8px;
                                                        border-radius: 9999px;
                                                        background: var(--nk-colors-connectionIndicator);
                                                        border: 1px solid var(--nk-colors-selectedOptionBorder);
                                                        margin-left: 8px;
                                                    "></div>
                                                </div>
                                            }.into_any()
                                        } else if is_pending() {
                                            // Pending/Confirm state - matches RainbowKit
                                            view! {
                                                <div style="display: flex; align-items: center; flex-direction: row; margin-right: 6px;">
                                                    <span style="
                                                        font-size: 14px;
                                                        font-weight: 500;
                                                        color: var(--nk-colors-modalText);
                                                    ">
                                                        "Confirm"
                                                    </span>
                                                    <div style="
                                                        width: 8px;
                                                        height: 8px;
                                                        border-radius: 9999px;
                                                        background: var(--nk-colors-standby);
                                                        margin-left: 8px;
                                                    "></div>
                                                </div>
                                            }.into_any()
                                        } else {
                                            view! { <span></span> }.into_any()
                                        }
                                    }}
                                </div>
                            </button>
                        }
                    }
                />

                // Show message if no chains configured
                <Show when=move || available_chains.get_value().is_empty()>
                    <Text
                        as_element="p"
                        size="14px"
                        color="modalTextSecondary"
                        additional_style="text-align: center; padding: 32px;"
                    >
                        "No networks configured."
                    </Text>
                </Show>

                // Disconnect option (shown when on unsupported network) - matches RainbowKit
                <Show when=move || wallet.is_connected.get() && !is_chain_supported()>
                    // Separator line
                    <div style="background: var(--nk-colors-generalBorderDim); height: 1px; margin: 0 8px;"></div>
                    // Disconnect button using MenuButton style
                    <button
                        class="nk-chain-btn"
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
                            color: var(--nk-colors-error);
                            text-align: left;
                            cursor: pointer;
                        "
                        on:click=move |ev| handle_disconnect.run(ev)
                    >
                        <div style="
                            display: flex;
                            align-items: center;
                            flex-direction: row;
                            justify-content: space-between;
                            width: 100%;
                        ">
                            <div style="
                                display: flex;
                                align-items: center;
                                flex-direction: row;
                                gap: 4px;
                                height: 28px;
                            ">
                                // Disconnect icon placeholder (28px square)
                                <div style="
                                    width: 28px;
                                    height: 28px;
                                    display: flex;
                                    align-items: center;
                                    justify-content: center;
                                    margin-right: 8px;
                                    color: var(--nk-colors-error);
                                ">
                                    // Simple X icon
                                    <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                                        <path d="M18 6L6 18M6 6l12 12"/>
                                    </svg>
                                </div>
                                <div>"Disconnect"</div>
                            </div>
                        </div>
                    </button>
                </Show>
            </div>
            </div>
        </Dialog>
    }
}
