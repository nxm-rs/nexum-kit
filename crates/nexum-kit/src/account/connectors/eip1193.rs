//! EIP-1193 connector trait and types

use std::cell::RefCell;

use alloy::network::Ethereum;
use alloy::primitives::Address;
use alloy::providers::RootProvider;
use alloy_chains::Chain;
use alloy_eip1193::{Eip1193Transport, WalletLayer, ext::Eip1193};
use async_trait::async_trait;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

use crate::account::account_connector::{ConnectionLifecycle, ConnectorMetadata};
use crate::account::alloy_provider::IntoAlloyProvider;
use crate::config::AccountError;

/// EIP-1193 connect event data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProviderConnectInfo {
    pub chain: Chain,
}

/// EIP-1193 RPC error (used by disconnect event).
#[derive(Debug, Clone)]
pub struct ProviderRpcError {
    pub code: i32,
    pub message: String,
    pub data: Option<JsValue>,
}

/// EIP-1193 provider message event data.
#[derive(Debug, Clone)]
pub struct ProviderMessage {
    pub message_type: String,
    pub data: JsValue,
}

/// Handle to a registered event listener.
pub struct EventHandle {
    event: &'static str,
    closure: Closure<dyn FnMut(JsValue)>,
}

impl std::fmt::Debug for EventHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EventHandle")
            .field("event", &self.event)
            .finish_non_exhaustive()
    }
}

/// Storage for event listeners.
pub type ListenerStorage = RefCell<Vec<EventHandle>>;

/// Trait for EIP-1193 injected provider connectors.
///
/// Provides default implementations for event subscription, Alloy provider
/// integration, and connection lifecycle. Implementors only need to provide
/// `js_provider()` and `listeners()`.
pub trait Eip1193Connector: ConnectorMetadata + Send + Sync {
    /// The raw EIP-1193 provider object.
    fn js_provider(&self) -> &JsValue;

    /// Storage for event handles.
    fn listeners(&self) -> &ListenerStorage;

    /// Subscribe to account changes.
    fn on_accounts_changed<F>(&self, callback: F)
    where
        F: Fn(Vec<Address>) + 'static,
    {
        let closure = Closure::wrap(Box::new(move |accounts: JsValue| {
            if let Ok(accounts_array) = accounts.dyn_into::<js_sys::Array>() {
                let addresses: Vec<Address> = accounts_array
                    .iter()
                    .filter_map(|v| v.as_string())
                    .filter_map(|s| s.parse().ok())
                    .collect();
                callback(addresses);
            }
        }) as Box<dyn FnMut(JsValue)>);

        self.add_listener("accountsChanged", closure);
    }

    /// Subscribe to chain changes.
    fn on_chain_changed<F>(&self, callback: F)
    where
        F: Fn(Chain) + 'static,
    {
        let closure = Closure::wrap(Box::new(move |chain_id_hex: JsValue| {
            if let Some(s) = chain_id_hex.as_string() {
                if let Ok(chain_id) = u64::from_str_radix(s.trim_start_matches("0x"), 16) {
                    callback(Chain::from(chain_id));
                }
            }
        }) as Box<dyn FnMut(JsValue)>);

        self.add_listener("chainChanged", closure);
    }

    /// Subscribe to disconnect events.
    fn on_disconnect<F>(&self, callback: F)
    where
        F: Fn(ProviderRpcError) + 'static,
    {
        let closure = Closure::wrap(Box::new(move |error: JsValue| {
            let code = js_sys::Reflect::get(&error, &"code".into())
                .ok()
                .and_then(|v| v.as_f64())
                .map(|n| n as i32)
                .unwrap_or(0);

            let message = js_sys::Reflect::get(&error, &"message".into())
                .ok()
                .and_then(|v| v.as_string())
                .unwrap_or_default();

            let data = js_sys::Reflect::get(&error, &"data".into())
                .ok()
                .filter(|v| !v.is_undefined());

            callback(ProviderRpcError { code, message, data });
        }) as Box<dyn FnMut(JsValue)>);

        self.add_listener("disconnect", closure);
    }

    /// Subscribe to connect events.
    fn on_connect<F>(&self, callback: F)
    where
        F: Fn(ProviderConnectInfo) + 'static,
    {
        let closure = Closure::wrap(Box::new(move |info: JsValue| {
            if let Ok(chain_id_hex) = js_sys::Reflect::get(&info, &"chainId".into()) {
                if let Some(s) = chain_id_hex.as_string() {
                    if let Ok(chain_id) = u64::from_str_radix(s.trim_start_matches("0x"), 16) {
                        callback(ProviderConnectInfo { chain: Chain::from(chain_id) });
                    }
                }
            }
        }) as Box<dyn FnMut(JsValue)>);

        self.add_listener("connect", closure);
    }

    /// Subscribe to message events.
    fn on_message<F>(&self, callback: F)
    where
        F: Fn(ProviderMessage) + 'static,
    {
        let closure = Closure::wrap(Box::new(move |message: JsValue| {
            let message_type = js_sys::Reflect::get(&message, &"type".into())
                .ok()
                .and_then(|v| v.as_string())
                .unwrap_or_default();

            let data = js_sys::Reflect::get(&message, &"data".into())
                .unwrap_or(JsValue::UNDEFINED);

            callback(ProviderMessage { message_type, data });
        }) as Box<dyn FnMut(JsValue)>);

        self.add_listener("message", closure);
    }

    /// Remove all event listeners from the provider.
    fn remove_all_listeners(&self) {
        let provider = self.js_provider();
        let mut listeners = self.listeners().borrow_mut();

        let remove_fn = js_sys::Reflect::get(provider, &"removeListener".into())
            .ok()
            .and_then(|f| f.dyn_into::<js_sys::Function>().ok());

        for handle in listeners.drain(..) {
            if let Some(ref remove_fn) = remove_fn {
                let _ = remove_fn.call2(
                    provider,
                    &handle.event.into(),
                    handle.closure.as_ref().unchecked_ref(),
                );
            }
        }
    }

    /// Register an event listener with the provider.
    fn add_listener(&self, event: &'static str, closure: Closure<dyn FnMut(JsValue)>) {
        let provider = self.js_provider();

        let on_fn = match js_sys::Reflect::get(provider, &"on".into()) {
            Ok(f) => match f.dyn_into::<js_sys::Function>() {
                Ok(f) => f,
                Err(_) => {
                    log::warn!("Provider 'on' is not a function");
                    return;
                }
            },
            Err(_) => {
                log::warn!("Provider does not have 'on' method");
                return;
            }
        };

        if let Err(e) = on_fn.call2(provider, &event.into(), closure.as_ref().unchecked_ref()) {
            log::warn!("Failed to register {} listener: {:?}", event, e);
            return;
        }

        self.listeners().borrow_mut().push(EventHandle { event, closure });
    }
}

// Blanket implementations

impl<T: Eip1193Connector> IntoAlloyProvider for T {
    fn provider(&self) -> RootProvider<Ethereum> {
        let transport = Eip1193Transport::new(self.js_provider().clone());
        RootProvider::new(transport.into_client())
    }

    fn wallet_layer(&self) -> WalletLayer {
        WalletLayer::new(self.js_provider().clone())
    }
}

#[async_trait(?Send)]
impl<T: Eip1193Connector> ConnectionLifecycle for T {
    async fn connect(&self) -> Result<Address, AccountError> {
        let accounts = IntoAlloyProvider::provider(self).request_accounts().await.map_err(|e| {
            AccountError::provider(format!("Failed to request accounts: {:?}", e))
        })?;

        accounts
            .first()
            .copied()
            .ok_or_else(|| AccountError::provider("No accounts returned"))
    }

    async fn reconnect(&self) -> Result<Address, AccountError> {
        let accounts = self.accounts().await?;
        accounts.first().copied().ok_or(AccountError::NotConnected)
    }

    async fn disconnect(&self) -> Result<(), AccountError> {
        self.remove_all_listeners();
        Ok(())
    }
}
