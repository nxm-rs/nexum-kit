use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{CustomEvent, Event};
use serde::{Deserialize, Serialize};
use js_sys::Reflect;

use super::eip1193::{InjectedProvider, ListenerStorage};
use super::{ConnectorInfo, ConnectorMetadata, ConnectorMethod, DownloadUrls};

/// EIP-6963 Provider Information
///
/// This matches the structure defined in EIP-6963:
/// https://eips.ethereum.org/EIPS/eip-6963
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EIP6963ProviderInfo {
    /// Unique identifier for this provider instance (UUIDv4)
    pub uuid: String,
    /// Human-readable wallet name
    pub name: String,
    /// Icon as a data URL (SVG or PNG)
    pub icon: String,
    /// EIP-6963 Reverse DNS identifier (e.g., "io.metamask", "com.trustwallet.app")
    pub rdns: String,
}

/// EIP-6963 Provider - combines info with the actual provider object
#[derive(Debug, Clone)]
pub struct EIP6963Provider {
    pub info: EIP6963ProviderInfo,
    pub provider: JsValue,
}

/// EIP-6963 Connector - wraps a discovered provider for use with the connector system.
///
/// This connector is created from an EIP-6963 discovered provider and implements
/// all the necessary traits to work with the lattice connector infrastructure.
pub struct Eip6963Connector {
    info: EIP6963ProviderInfo,
    connector_info: ConnectorInfo,
    provider: JsValue,
    listeners: ListenerStorage,
}

impl std::fmt::Debug for Eip6963Connector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Eip6963Connector")
            .field("name", &self.info.name)
            .field("rdns", &self.info.rdns)
            .finish()
    }
}

// WASM is single-threaded
unsafe impl Send for Eip6963Connector {}
unsafe impl Sync for Eip6963Connector {}

impl Eip6963Connector {
    /// Create a new connector from an EIP-6963 discovered provider.
    pub fn new(eip6963_provider: EIP6963Provider) -> Self {
        // Leak the strings so we can use 'static references in ConnectorInfo
        // This is acceptable since these are created once per wallet discovery
        let id: &'static str = Box::leak(eip6963_provider.info.rdns.clone().into_boxed_str());
        let name: &'static str = Box::leak(eip6963_provider.info.name.clone().into_boxed_str());
        let icon_url: &'static str = Box::leak(eip6963_provider.info.icon.clone().into_boxed_str());

        let connector_info = ConnectorInfo {
            id,
            name,
            rdns: Some(id),
            icon_url,
            icon_background: "#fff",
            icon_accent: None,
            download_urls: Some(DownloadUrls::default()),
        };

        Self {
            info: eip6963_provider.info,
            connector_info,
            provider: eip6963_provider.provider,
            listeners: ListenerStorage::default(),
        }
    }

    /// Get the EIP-6963 provider info.
    pub fn eip6963_info(&self) -> &EIP6963ProviderInfo {
        &self.info
    }
}

// Note: We don't implement Drop to call remove_all_listeners() because:
// 1. disconnect() already handles cleanup when explicitly disconnecting
// 2. If the connector is dropped without disconnect(), the closures will just be GC'd
// 3. Calling remove_all_listeners() in Drop can cause issues if listeners RefCell is borrowed

impl ConnectorMetadata for Eip6963Connector {
    fn metadata(&self) -> &ConnectorInfo {
        &self.connector_info
    }

    fn is_installed(&self) -> bool {
        !self.provider.is_undefined() && !self.provider.is_null()
    }

    fn preferred_method(&self) -> ConnectorMethod {
        ConnectorMethod::Injected
    }

    fn mobile_uri(&self, _wc_uri: &str) -> Option<String> {
        None
    }

    fn qr_code_uri(&self, wc_uri: &str) -> Option<String> {
        Some(wc_uri.to_string())
    }
}

impl InjectedProvider for Eip6963Connector {
    fn js_provider(&self) -> &JsValue {
        &self.provider
    }

    fn listeners(&self) -> &ListenerStorage {
        &self.listeners
    }
}

/// Setup EIP-6963 discovery with a callback for reactive updates
///
/// This is the Leptos-friendly version that calls a callback whenever a new provider
/// is discovered. Use this with a WriteSignal to reactively update your UI.
pub fn setup_eip6963_discovery<F>(on_provider_discovered: F)
where
    F: Fn(EIP6963Provider) + 'static,
{
    let window = match web_sys::window() {
        Some(w) => w,
        None => {
            tracing::warn!(target: "lattice::eip6963", "no window object available");
            return;
        }
    };

    // Create event listener
    let closure = Closure::wrap(Box::new(move |event: Event| {
        tracing::debug!(target: "lattice::eip6963", "received event");

        if let Ok(custom_event) = event.dyn_into::<CustomEvent>() {
            let detail = custom_event.detail();
            tracing::trace!(target: "lattice::eip6963", "got event detail");

            // Parse provider info from detail.info
            if let Ok(info_obj) = Reflect::get(&detail, &JsValue::from_str("info")) {
                tracing::trace!(target: "lattice::eip6963", "got info object");

                // Extract fields manually
                let uuid = Reflect::get(&info_obj, &JsValue::from_str("uuid"))
                    .ok()
                    .and_then(|v| v.as_string())
                    .unwrap_or_else(|| "unknown".to_string());

                let name = Reflect::get(&info_obj, &JsValue::from_str("name"))
                    .ok()
                    .and_then(|v| v.as_string())
                    .unwrap_or_else(|| "Unknown Wallet".to_string());

                let icon = Reflect::get(&info_obj, &JsValue::from_str("icon"))
                    .ok()
                    .and_then(|v| v.as_string())
                    .unwrap_or_default();

                let rdns = Reflect::get(&info_obj, &JsValue::from_str("rdns"))
                    .ok()
                    .and_then(|v| v.as_string())
                    .unwrap_or_default();

                // Get provider object from detail.provider
                if let Ok(provider_obj) = Reflect::get(&detail, &JsValue::from_str("provider")) {
                    let info = EIP6963ProviderInfo {
                        uuid,
                        name: name.clone(),
                        icon,
                        rdns,
                    };

                    let provider = EIP6963Provider {
                        info,
                        provider: provider_obj,
                    };

                    tracing::info!(target: "lattice::eip6963", %name, "discovered provider");
                    on_provider_discovered(provider);
                } else {
                    tracing::warn!(target: "lattice::eip6963", "no provider object in detail");
                }
            } else {
                tracing::warn!(target: "lattice::eip6963", "no info object in detail");
            }
        }
    }) as Box<dyn FnMut(_)>);

    // Add event listener
    if let Err(e) = window.add_event_listener_with_callback(
        "eip6963:announceProvider",
        closure.as_ref().unchecked_ref(),
    ) {
        tracing::error!(target: "lattice::eip6963", error = ?e, "failed to add event listener");
        return;
    }

    // Keep closure alive
    closure.forget();

    tracing::info!(target: "lattice::eip6963", "event listener registered");

    // Request providers - dispatch the request event
    let request_event = CustomEvent::new("eip6963:requestProvider")
        .expect("Failed to create eip6963:requestProvider event");

    if let Err(e) = window.dispatch_event(&request_event) {
        tracing::error!(target: "lattice::eip6963", error = ?e, "failed to dispatch request");
    } else {
        tracing::info!(target: "lattice::eip6963", "dispatched requestProvider event");
    }
}
