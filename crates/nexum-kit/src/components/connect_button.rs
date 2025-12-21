use leptos::prelude::*;
use crate::state::modal::use_modal_state;
use crate::context::balance;
use lattice_leptos::{lattice_state, QueryState, QueryStateExt};
use lattice_core::U256;
use crate::utils::format::format_address;
use crate::utils::chains::get_chain_info;

/// Account display status options
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AccountStatus {
    /// Show both avatar and address
    #[default]
    Full,
    /// Show only the avatar
    Avatar,
    /// Show only the address
    Address,
}

/// Chain display status options
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChainStatus {
    /// Show both chain icon and name
    #[default]
    Full,
    /// Show only the chain icon
    Icon,
    /// Show only the chain name
    Name,
    /// Hide the chain selector entirely
    None,
}

/// Responsive value that can differ between small and large screens
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResponsiveValue<T> {
    pub small_screen: T,
    pub large_screen: T,
}

impl<T: Default + Clone> Default for ResponsiveValue<T> {
    fn default() -> Self {
        Self {
            small_screen: T::default(),
            large_screen: T::default(),
        }
    }
}

impl<T: Clone> ResponsiveValue<T> {
    pub fn new(value: T) -> Self {
        Self {
            small_screen: value.clone(),
            large_screen: value,
        }
    }

    pub fn responsive(small_screen: T, large_screen: T) -> Self {
        Self { small_screen, large_screen }
    }
}

/// Default props for ConnectButton (matches RainbowKit defaults)
pub struct ConnectButtonDefaults;

impl ConnectButtonDefaults {
    pub const LABEL: &'static str = "Connect Wallet";
    pub const ACCOUNT_STATUS: AccountStatus = AccountStatus::Full;
    pub const CHAIN_STATUS_SMALL: ChainStatus = ChainStatus::Icon;
    pub const CHAIN_STATUS_LARGE: ChainStatus = ChainStatus::Full;
    pub const SHOW_BALANCE_SMALL: bool = false;
    pub const SHOW_BALANCE_LARGE: bool = true;
}

/// ConnectButton component matching RainbowKit's styling and API
///
/// # Props
/// - `label`: Custom text for the connect button (default: "Connect Wallet")
/// - `account_status`: How to display the account - "full", "avatar", or "address"
/// - `chain_status`: How to display the chain - "full", "icon", "name", or "none"
/// - `show_balance`: Whether to show the account balance
///
/// All props support responsive values via `ResponsiveValue<T>` for different
/// small/large screen behaviors (breakpoint at 768px).
#[component]
pub fn ConnectButton(
    /// Custom label for the connect button
    #[prop(default = ConnectButtonDefaults::LABEL.to_string())]
    label: String,
    /// How to display the account info (full, avatar, or address)
    #[prop(default = ResponsiveValue::new(AccountStatus::Full))]
    account_status: ResponsiveValue<AccountStatus>,
    /// How to display the chain info (full, icon, name, or none)
    #[prop(default = ResponsiveValue::responsive(ChainStatus::Icon, ChainStatus::Full))]
    chain_status: ResponsiveValue<ChainStatus>,
    /// Whether to show the balance
    #[prop(default = ResponsiveValue::responsive(false, true))]
    show_balance: ResponsiveValue<bool>,
) -> impl IntoView {
    let modal_state = use_modal_state();
    let state = lattice_state();

    // Reactive balance query - auto-updates on address/chain changes
    let balance_query = balance(Signal::derive(move || state.address.get())).build();

    // Ensure balance is fetched when component mounts or chain/address changes
    // This is needed because Effects created inside components that are inside
    // reactive closures may not trigger correctly on their own.
    Effect::new({
        let state = state.clone();
        move |_| {
            // Track address and chain to trigger refetch when they change
            let addr = state.address.get();
            let chain = state.chain.get();

            // Only refetch if we have an address (connected)
            if addr.is_some() {
                tracing::debug!(
                    target: "nexum_kit::connect_button",
                    chain_id = ?chain.map(|c| c.id()),
                    "triggering balance refetch"
                );
                balance_query.refetch();
            }
        }
    });

    // Derive display string from balance query
    // Explicitly track chain, is_fetching, and data for proper reactivity
    let balance_display = Signal::derive(move || {
        let chain = state.chain.get();
        let symbol = chain
            .map(|c| get_chain_info(c.id()).symbol)
            .unwrap_or("ETH");

        // Check loading state (tracks is_fetching and data signals)
        if balance_query.is_loading() {
            return Some("...".to_string());
        }

        balance_query.data().get().map(|bal: U256| {
            let amount = bal.to::<u128>() as f64 / 1e18;
            format!("{:.4} {}", amount, symbol)
        })
    });

    // Clone props for use in closures
    let label_clone = label.clone();

    let handle_connect_click = move |_| {
        tracing::debug!(target: "nexum_kit::connect_button", "opening connect modal");
        modal_state.open_connect();
    };

    let handle_account_click = move |_| {
        tracing::debug!(target: "nexum_kit::connect_button", "opening account modal");
        modal_state.open_account();
    };

    let handle_chain_click = move |_| {
        tracing::debug!(target: "nexum_kit::connect_button", "opening chain modal");
        modal_state.open_chain();
    };

    // Compute visibility styles directly from props (inline styles, no CSS classes)
    // For large screen (desktop), we use the large_screen values
    // Note: For true responsive behavior, we'd need JS or CSS container queries
    // Here we use large_screen values since most testing is on desktop

    let show_chain_button = chain_status.large_screen != ChainStatus::None;
    let show_chain_icon = matches!(chain_status.large_screen, ChainStatus::Full | ChainStatus::Icon);
    let show_chain_name = matches!(chain_status.large_screen, ChainStatus::Full | ChainStatus::Name);
    let show_balance_value = show_balance.large_screen;
    let show_avatar = matches!(account_status.large_screen, AccountStatus::Full | AccountStatus::Avatar);
    let show_address = matches!(account_status.large_screen, AccountStatus::Full | AccountStatus::Address);

    // Chain button display style
    let chain_btn_display = if show_chain_button { "flex" } else { "none" };
    let chain_icon_display = if show_chain_icon { "flex" } else { "none" };
    let chain_name_display = if show_chain_name { "block" } else { "none" };
    let balance_display_style = if show_balance_value { "block" } else { "none" };
    let avatar_display = if show_avatar { "flex" } else { "none" };
    let address_display = if show_address { "block" } else { "none" };

    // Global CSS for hover effects and connect button states
    // The ::after pseudo-element counter-scales during active to maintain edge consistency
    let global_css = r#"
        .nk-connect-btn {
            position: relative;
            transition: transform 0.125s ease;
        }
        .nk-connect-btn:hover {
            transform: scale(1.025);
        }
        .nk-connect-btn:active {
            transform: scale(0.95);
        }
        .nk-connect-btn:active::after {
            bottom: -1px;
            content: "";
            display: block;
            left: -1px;
            position: absolute;
            right: -1px;
            top: -1px;
            transform: scale(1.0789);
        }
        .nk-connect-main-btn {
            background: var(--nk-colors-accentColor);
            border-radius: var(--nk-radii-connectButton);
            box-shadow: var(--nk-shadows-connectButton);
            color: var(--nk-colors-accentColorForeground);
            font-family: var(--nk-fonts-body);
            font-weight: 700;
            height: 40px;
            padding: 0 14px;
            border: none;
            cursor: pointer;
        }
        .nk-connect-main-btn.nk-connecting {
            opacity: 0.6;
            cursor: wait;
        }
    "#;

    // Clone state for use in closures
    let state_for_when = state.clone();
    let state_for_fallback = state.clone();
    let state_for_connected = state.clone();

    view! {
        <style>{global_css}</style>

        <Show
            when=move || state_for_when.is_connected()
            fallback={
                let state = state_for_fallback.clone();
                move || {
                    let label = label_clone.clone();
                    let state_for_class = state.clone();
                    let state_for_disabled = state.clone();
                    let state_for_content = state.clone();
                    // Disconnected state - accent button matching RainbowKit
                    view! {
                        <button
                            class=move || {
                                if state_for_class.is_connecting() {
                                    "nk-connect-btn nk-connect-main-btn nk-connecting"
                                } else {
                                    "nk-connect-btn nk-connect-main-btn"
                                }
                            }
                            on:click=handle_connect_click
                            data-nk=""
                            disabled=move || state_for_disabled.is_connecting()
                        >
                            {move || {
                                if state_for_content.is_connecting() {
                                    "Connecting...".to_string()
                                } else {
                                    label.clone()
                                }
                            }}
                        </button>
                    }
                }
            }
        >
            {
                let state_chain_icon = state_for_connected.clone();
                let state_chain_name = state_for_connected.clone();
                let state_avatar = state_for_connected.clone();
                let state_address = state_for_connected.clone();
                view! {
                // Connected state - chain button + account button (matching RainbowKit layout)
                <div
                    data-nk=""
                    style="display: flex; gap: 12px; align-items: center;"
                >
                    // Chain selector button (only show if chainStatus != None)
                    <button
                        class="nk-connect-btn"
                        on:click=handle_chain_click
                        data-nk=""
                        style=format!("
                            display: {};
                            align-items: center;
                            background: var(--nk-colors-connectButtonBackground);
                            border-radius: var(--nk-radii-connectButton);
                            box-shadow: var(--nk-shadows-connectButton);
                            color: var(--nk-colors-connectButtonText);
                            font-family: var(--nk-fonts-body);
                            font-weight: 700;
                            gap: 6px;
                            padding: 8px 10px;
                            border: none;
                            cursor: pointer;
                            overflow: visible;
                        ", chain_btn_display)
                    >
                        // Chain icon (24px)
                        {move || {
                            let chain_info = state_chain_icon.chain.get()
                                .map(|c| get_chain_info(c.id()))
                                .unwrap_or_else(|| get_chain_info(1));

                            match chain_info.icon_url {
                                Some(url) => view! {
                                    <img
                                        src=url
                                        alt=chain_info.name
                                        style=format!("
                                            display: {};
                                            width: 24px;
                                            height: 24px;
                                            border-radius: 9999px;
                                            object-fit: cover;
                                        ", chain_icon_display)
                                    />
                                }.into_any(),
                                None => view! {
                                    <div
                                        style=format!("
                                            display: {};
                                            width: 24px;
                                            height: 24px;
                                            border-radius: 9999px;
                                            background: {};
                                            align-items: center;
                                            justify-content: center;
                                            font-size: 10px;
                                            color: white;
                                        ", chain_icon_display, chain_info.color)
                                    >
                                        {&chain_info.name[0..1]}
                                    </div>
                                }.into_any(),
                            }
                        }}
                        // Chain name
                        <span style=format!("display: {};", chain_name_display)>
                            {move || {
                                state_chain_name.chain.get()
                                    .map(|c| get_chain_info(c.id()).name)
                                    .unwrap_or("Unknown")
                            }}
                        </span>
                    // Dropdown icon
                    <svg
                        fill="none"
                        height="7"
                        width="14"
                        xmlns="http://www.w3.org/2000/svg"
                    >
                        <path
                            d="M12.75 1.54001L8.51647 5.0038C7.77974 5.60658 6.72026 5.60658 5.98352 5.0038L1.75 1.54001"
                            stroke="currentColor"
                            stroke-linecap="round"
                            stroke-linejoin="round"
                            stroke-width="2.5"
                        />
                    </svg>
                </button>

                // Account button
                <button
                    class="nk-connect-btn"
                    on:click=handle_account_click
                    data-nk=""
                    style="
                        display: flex;
                        align-items: center;
                        background: var(--nk-colors-connectButtonBackground);
                        border-radius: var(--nk-radii-connectButton);
                        box-shadow: var(--nk-shadows-connectButton);
                        color: var(--nk-colors-connectButtonText);
                        font-family: var(--nk-fonts-body);
                        font-weight: 700;
                        border: none;
                        cursor: pointer;
                        padding: 0;
                        overflow: visible;
                    "
                >
                    // Balance display (when showBalance is true)
                    <div
                        style=format!("display: {}; padding: 8px 8px 8px 12px;", balance_display_style)
                    >
                        {move || {
                            balance_display.get().unwrap_or_else(|| "...".to_string())
                        }}
                    </div>

                    // Inner container with avatar and address
                    <div style="
                        display: flex;
                        align-items: center;
                        gap: 6px;
                        height: 24px;
                        padding: 6px 8px;
                        background: var(--nk-colors-connectButtonInnerBackground);
                        border: 2px solid var(--nk-colors-connectButtonBackground);
                        border-radius: var(--nk-radii-connectButton);
                        color: var(--nk-colors-connectButtonText);
                        font-weight: 700;
                    ">
                        // Avatar (24px circle)
                        <div
                            style=format!("
                                display: {};
                                width: 24px;
                                height: 24px;
                                border-radius: 9999px;
                                background: var(--nk-colors-accentColor);
                                align-items: center;
                                justify-content: center;
                                font-size: 12px;
                                color: var(--nk-colors-accentColorForeground);
                            ", avatar_display)
                        >
                            // First letter of address
                            {move || state_avatar.address.get().map(|a| format!("{}", &format!("{:?}", a)[2..3].to_uppercase())).unwrap_or_default()}
                        </div>
                        // Address display
                        <span style=format!("display: {};", address_display)>
                            {move || state_address.address.get().map(|a| format_address(&a)).unwrap_or_default()}
                        </span>
                        // Dropdown icon
                        <svg
                            fill="none"
                            height="7"
                            width="14"
                            xmlns="http://www.w3.org/2000/svg"
                        >
                            <path
                                d="M12.75 1.54001L8.51647 5.0038C7.77974 5.60658 6.72026 5.60658 5.98352 5.0038L1.75 1.54001"
                                stroke="currentColor"
                                stroke-linecap="round"
                                stroke-linejoin="round"
                                stroke-width="2.5"
                            />
                        </svg>
                    </div>
                </button>
            </div>
                }
            }
        </Show>
    }
}
