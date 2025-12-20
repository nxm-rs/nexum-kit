//! NexumKitProvider - root provider component
//!
//! Provides all state and configuration to child components.

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::HtmlStyleElement;
use crate::state::modal::provide_modal_state;
use crate::state::account::{AccountState, provide_account_state};
use crate::state::transaction::provide_transaction_store;
use crate::config::NexumKitConfig;
use crate::theme::{Theme, ThemeOptions};
use crate::i18n::{Locale, provide_i18n};

/// Main NexumKit provider component
///
/// Wraps your application and provides all NexumKit state and configuration.
///
/// # Example
/// ```rust,ignore
/// use nexum_kit::{NexumKitProvider, NexumKitConfig, chains, LightTheme};
///
/// let config = NexumKitConfig::builder()
///     .app_name("My App")
///     .chains(vec![chains::mainnet(), chains::sepolia()])
///     .build();
///
/// view! {
///     <NexumKitProvider config=config theme=LightTheme>
///         <App />
///     </NexumKitProvider>
/// }
/// ```
#[component]
pub fn NexumKitProvider<T: Theme + Clone + 'static>(
    /// NexumKit configuration
    config: NexumKitConfig,
    /// Theme to use (LightTheme, DarkTheme, or MidnightTheme)
    #[prop(optional)] theme: Option<T>,
    /// Theme customization options
    #[prop(optional)] theme_options: Option<ThemeOptions>,
    /// Locale for internationalization
    #[prop(optional)] locale: Option<Locale>,
    children: Children,
) -> impl IntoView where T: Default {
    // Provide modal state
    provide_modal_state();

    // Provide account state
    let account_state = AccountState::new();
    provide_account_state(account_state);

    // Provide config as context
    provide_context(config);

    // Provide transaction store
    provide_transaction_store();

    // Provide i18n
    provide_i18n(locale.unwrap_or_default());

    // Build theme with options
    let theme_instance = theme.unwrap_or_default();
    let options = theme_options.unwrap_or_default();
    let theme_vars = theme_instance.build(&options);
    let css_string = theme_vars.to_css_string();

    // Inject CSS variables globally
    Effect::new(move |_| {
        if let Some(document) = web_sys::window().and_then(|w| w.document()) {
            if let Some(head) = document.head() {
                let style_id = "nexumkit-theme-vars";
                let style_element = if let Some(existing) = document.get_element_by_id(style_id) {
                    existing.dyn_into::<HtmlStyleElement>().ok()
                } else {
                    document.create_element("style").ok()
                        .and_then(|el| {
                            el.set_id(style_id);
                            let _ = head.append_child(&el);
                            el.dyn_into::<HtmlStyleElement>().ok()
                        })
                };

                if let Some(style) = style_element {
                    let global_css = format!(":root {{ {} }}", css_string);
                    style.set_inner_html(&global_css);
                }
            }
        }
    });

    view! {
        <div data-nk="">
            {children()}
        </div>
    }
}

/// Get the NexumKitConfig from context
pub fn config() -> NexumKitConfig {
    expect_context::<NexumKitConfig>()
}
