use leptos::prelude::*;
use leptos::callback::{UnsyncCallback, Callback};
use crate::components::primitives::{Dialog, Text, BoxFontWeight};
use crate::state::modal::{use_modal_state, ModalType};
use crate::state::account::account_state;
use crate::config::NexumKitConfig;
use crate::utils::format::format_address;
use wasm_bindgen_futures::spawn_local;

#[component]
pub fn AccountModal() -> impl IntoView {
    let modal_state = use_modal_state();
    let state = account_state();
    let config = StoredValue::new(expect_context::<NexumKitConfig>());

    let is_open = modal_state.is_open(ModalType::Account);
    let on_close = UnsyncCallback::new(move |_| modal_state.close());

    let handle_disconnect = {
        Callback::new(move |_| {
            let cfg = config.get_value();
            let storage = cfg.storage.clone();
            spawn_local(async move {
                tracing::info!(target: "nexum_kit::modal", "disconnecting");
                let _ = state.disconnect(Some(storage.as_ref())).await;
                modal_state.close();
            });
        })
    };

    view! {
        <Dialog open=is_open on_close=on_close>
            <Show when=move || state.is_connected()>
                <Text
                    as_element="h2"
                    size="24px"
                    font_weight=BoxFontWeight::Bold
                    color="modalText"
                    additional_style="margin-bottom: 16px;"
                >
                    "Account"
                </Text>

                // Address display
                <div style="
                    padding: 16px;
                    background: var(--nk-colors-modalBackgroundSecondary);
                    border-radius: var(--nk-radii-modal);
                    margin-bottom: 16px;
                ">
                    <Text
                        as_element="p"
                        size="12px"
                        color="modalTextSecondary"
                        additional_style="margin-bottom: 4px;"
                    >
                        "Connected Address"
                    </Text>
                    <Text
                        as_element="p"
                        size="16px"
                        font_weight=BoxFontWeight::Semibold
                        color="modalText"
                        additional_style="font-family: monospace;"
                    >
                        {move || state.address.get().map(|a| format_address(&a)).unwrap_or_default()}
                    </Text>
                </div>

                // Disconnect button
                <button
                    style="
                        width: 100%;
                        padding: 12px 16px;
                        background: var(--nk-colors-modalBackground);
                        border: 1px solid var(--nk-colors-actionButtonBorder);
                        border-radius: var(--nk-radii-actionButton);
                        color: var(--nk-colors-error);
                        font-family: var(--nk-fonts-body);
                        font-size: 16px;
                        font-weight: 600;
                        cursor: pointer;
                        transition: all 0.125s ease;
                    "
                    on:click=move |ev| handle_disconnect.run(ev)
                >
                    "Disconnect"
                </button>
            </Show>
        </Dialog>
    }
}
