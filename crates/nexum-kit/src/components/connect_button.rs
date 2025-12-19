use leptos::prelude::*;
use crate::state::modal::use_modal_state;
use crate::hooks::use_wallet;
use crate::utils::format::format_address;

/// ConnectButton component matching RainbowKit's styling
/// - Disconnected: accent background, 40px height, pill-shaped
/// - Connected: shows address with avatar
#[component]
pub fn ConnectButton() -> impl IntoView {
    let modal_state = use_modal_state();
    let wallet = use_wallet();

    let handle_click = move |_| {
        if wallet.is_connected.get() {
            log::debug!("Opening account modal");
            modal_state.open_account();
        } else {
            log::debug!("Opening connect modal");
            modal_state.open_connect();
        }
    };

    view! {
        // CSS for touchable interactions
        <style>{"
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
        "}</style>

        <Show
            when=move || wallet.is_connected.get()
            fallback=move || {
                // Disconnected state - accent button matching RainbowKit
                view! {
                    <button
                        class="nk-connect-btn"
                        on:click=handle_click
                        data-nk=""
                        disabled=move || wallet.is_connecting.get()
                        style=move || {
                            let base = "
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
                            ";
                            if wallet.is_connecting.get() {
                                format!("{} opacity: 0.6; cursor: wait;", base)
                            } else {
                                base.to_string()
                            }
                        }
                    >
                        {move || {
                            if wallet.is_connecting.get() {
                                "Connecting...".to_string()
                            } else {
                                "Connect Wallet".to_string()
                            }
                        }}
                    </button>
                }
            }
        >
            // Connected state - account button matching RainbowKit
            <button
                class="nk-connect-btn"
                on:click=handle_click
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
                "
            >
                // Inner container with border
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
                    // Avatar placeholder (24px circle)
                    <div style="
                        width: 24px;
                        height: 24px;
                        border-radius: 9999px;
                        background: var(--nk-colors-accentColor);
                        display: flex;
                        align-items: center;
                        justify-content: center;
                        font-size: 12px;
                        color: var(--nk-colors-accentColorForeground);
                    ">
                        // First letter of address
                        {move || wallet.address.get().map(|a| format!("{}", &format!("{:?}", a)[2..3].to_uppercase())).unwrap_or_default()}
                    </div>
                    // Address display
                    <span>
                        {move || wallet.address.get().map(|a| format_address(&a)).unwrap_or_default()}
                    </span>
                </div>
            </button>
        </Show>
    }
}
