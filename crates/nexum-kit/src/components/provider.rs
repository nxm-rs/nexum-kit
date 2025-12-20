//! NexumKitProvider - root provider component
//!
//! Provides all state and configuration to child components.

use alloy::primitives::Address;
use alloy_chains::Chain;
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;
use web_sys::HtmlStyleElement;
use crate::state::modal::provide_modal_state;
use crate::state::account::{AccountState, provide_account_state};
use crate::state::transaction::provide_transaction_store;
use crate::config::{NexumKitConfig, storage_keys};
use crate::query::provide_query_cache;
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

    // Provide query cache
    let query_cache = provide_query_cache();

    // Cache invalidation: invalidate chain-specific queries when chain changes
    Effect::new({
        let query_cache = query_cache.clone();
        move |prev_chain: Option<Option<Chain>>| {
            let current_chain = account_state.chain.get();

            // Only invalidate if we had a previous chain and it changed
            if let (Some(Some(prev)), Some(current)) = (prev_chain, current_chain) {
                if prev.id() != current.id() {
                    tracing::info!(
                        target: "nexum_kit::provider",
                        prev_chain = prev.id(),
                        new_chain = current.id(),
                        "chain changed, invalidating cache"
                    );
                    query_cache.invalidate_chain(prev.id());
                }
            }

            current_chain
        }
    });

    // Cache invalidation: invalidate address-specific queries when account changes
    Effect::new({
        let query_cache = query_cache.clone();
        move |prev_address: Option<Option<Address>>| {
            let current_address = account_state.address.get();

            // Only invalidate if we had a previous address and it changed
            if let (Some(Some(prev)), Some(current)) = (prev_address, current_address) {
                if prev != current {
                    tracing::info!(
                        target: "nexum_kit::provider",
                        ?prev,
                        ?current,
                        "account changed, invalidating cache"
                    );
                    query_cache.invalidate_address(prev);
                }
            }

            current_address
        }
    });

    // Store config for use in effects
    let config_stored = StoredValue::new(config.clone());

    // Provide config as context
    provide_context(config);

    // Provide transaction store
    provide_transaction_store();

    // Provide i18n
    provide_i18n(locale.unwrap_or_default());

    // Auto-reconnect on mount (runs once)
    // Use StoredValue to track if we've already attempted auto-reconnect
    let reconnect_attempted = StoredValue::new(false);

    Effect::new(move |_| {
        // Only attempt once per provider lifetime
        if reconnect_attempted.get_value() {
            return;
        }
        reconnect_attempted.set_value(true);

        let cfg = config_stored.get_value();
        if !cfg.auto_reconnect {
            tracing::debug!(target: "nexum_kit::provider", "auto-reconnect disabled");
            return;
        }

        // Don't reconnect if already connected
        if account_state.is_connected() {
            tracing::debug!(target: "nexum_kit::provider", "already connected");
            return;
        }

        // Check for stored connector
        let last_connector_id = cfg.storage.get(storage_keys::LAST_CONNECTOR);
        let Some(connector_id) = last_connector_id else {
            tracing::debug!(target: "nexum_kit::provider", "no stored connector");
            return;
        };

        tracing::info!(target: "nexum_kit::provider", %connector_id, "found stored connector");

        // Find the connector in config
        let Some(connector) = cfg.find_connector(&connector_id) else {
            tracing::warn!(target: "nexum_kit::provider", %connector_id, "connector not found in config");
            cfg.storage.remove(storage_keys::LAST_CONNECTOR);
            return;
        };

        // Check if connector is installed
        if !connector.is_installed() {
            tracing::debug!(target: "nexum_kit::provider", %connector_id, "connector not installed");
            return;
        }

        // Attempt silent reconnection
        let storage = cfg.storage.clone();
        spawn_local(async move {
            let rpc_url_fn = {
                let cfg = cfg.clone();
                move |chain: alloy_chains::Chain| cfg.rpc_url(chain.id()).map(|s| s.to_string())
            };

            match account_state.reconnect_dyn(connector, rpc_url_fn, Some(storage.as_ref())).await {
                Ok(()) => {
                    tracing::info!(target: "nexum_kit::provider", "auto-reconnect successful");
                }
                Err(e) => {
                    tracing::debug!(target: "nexum_kit::provider", error = ?e, "auto-reconnect failed");
                    // Storage is already cleared in reconnect() on failure
                }
            }
        });
    });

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
