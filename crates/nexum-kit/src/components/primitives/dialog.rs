use leptos::prelude::*;
use leptos::portal::Portal;
use leptos::callback::UnsyncCallback;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{MouseEvent, KeyboardEvent};
use crate::theme::DialogBorderRadius;

#[component]
pub fn Dialog(
    #[prop(into)] open: Signal<bool>,
    #[prop(into)] on_close: UnsyncCallback<()>,
    /// Custom border radius for this dialog
    #[prop(optional)] border_radius: Option<DialogBorderRadius>,
    /// Custom padding for the dialog content (default: 16px)
    #[prop(optional)] padding: Option<&'static str>,
    /// Custom bottom padding (defaults to padding value)
    #[prop(optional)] padding_bottom: Option<&'static str>,
    children: ChildrenFn,
) -> impl IntoView {
    let padding = padding.unwrap_or("16px");
    let padding_bottom = padding_bottom.unwrap_or(padding);

    // Get border radius CSS value
    let border_radius_css = match border_radius {
        Some(DialogBorderRadius::None) => "0px".to_string(),
        Some(DialogBorderRadius::Small) => "8px".to_string(),
        Some(DialogBorderRadius::Medium) => "16px".to_string(),
        Some(DialogBorderRadius::Large) => "24px".to_string(),
        Some(DialogBorderRadius::Custom(ref v)) => v.clone(),
        Some(DialogBorderRadius::Theme) | None => "var(--nk-radii-modal, 24px)".to_string(),
    };
    // Add global ESC key listener once on mount
    Effect::new({
        let listener_added = StoredValue::new(false);
        move |_| {
            // Only add listener once
            if listener_added.get_value() {
                return;
            }
            listener_added.set_value(true);

            if let Some(document) = web_sys::window().and_then(|w| w.document()) {
                let on_close_clone = on_close.clone();
                let open_signal = open;
                let closure = Closure::<dyn Fn(KeyboardEvent)>::new(move |event: KeyboardEvent| {
                    // Only close if modal is open
                    if open_signal.get_untracked() && event.key() == "Escape" {
                        on_close_clone.run(());
                    }
                });

                let _ = document.add_event_listener_with_callback(
                    "keydown",
                    closure.as_ref().unchecked_ref()
                );

                // Store closure to keep it alive
                closure.forget();
            }
        }
    });

    // Pre-compute static content style once - use StoredValue for efficient cloning
    let content_style = StoredValue::new(format!(
        "background: var(--nk-colors-modalBackground, #FFF); \
         border-radius: {}; \
         padding: {}; \
         padding-bottom: {}; \
         width: 360px; \
         max-width: calc(100vw - 32px); \
         position: relative; \
         box-shadow: var(--nk-shadows-dialog, 0px 8px 32px rgba(0, 0, 0, 0.32)); \
         border: 1px solid var(--nk-colors-modalBorder, transparent); \
         display: flex; \
         flex-direction: column; \
         overflow: hidden; \
         box-sizing: border-box; \
         animation: nk-slideUp 350ms cubic-bezier(0.15, 1.15, 0.6, 1.00), nk-fadeIn 150ms ease;",
        border_radius_css, padding, padding_bottom
    ));

    view! {
        <Portal>
            // Global styles including animations and overlay
            <style>{"
                @keyframes nk-fadeIn {
                    from { opacity: 0; }
                    to { opacity: 1; }
                }
                @keyframes nk-slideUp {
                    from { transform: translateY(100%); }
                    to { transform: translateY(0); }
                }
                .nk-modal-overlay {
                    position: fixed;
                    top: -200px; left: -200px; right: -200px; bottom: -200px;
                    padding: 200px;
                    align-items: center;
                    justify-content: center;
                    background: var(--nk-colors-modalBackdrop, rgba(0, 0, 0, 0.3));
                    backdrop-filter: var(--nk-blurs-modalOverlay, blur(0px));
                    z-index: 2147483646;
                    animation: nk-fadeIn 150ms ease;
                    transform: translateZ(0);
                }
                .nk-modal-overlay.nk-open { display: flex; }
                .nk-modal-overlay.nk-closed { display: none; }
            "}</style>
            <div
                class=move || if open.get() { "nk-modal-overlay nk-open" } else { "nk-modal-overlay nk-closed" }
                on:click=move |ev: MouseEvent| {
                    if let Some(target) = ev.target() {
                        if let Some(element) = target.dyn_ref::<web_sys::HtmlElement>() {
                            if element.class_list().contains("nk-modal-overlay") {
                                on_close.run(());
                            }
                        }
                    }
                }
                data-nk=""
            >
                <div
                    class="nk-modal-content"
                    style=move || content_style.get_value()
                    on:click=|ev: MouseEvent| {
                        ev.stop_propagation();
                    }
                >
                    {children()}
                </div>
            </div>
        </Portal>
    }
}
