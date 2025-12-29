//! EIP-1193 connector trait and types

use std::cell::RefCell;

use alloy::network::Ethereum;
use alloy::primitives::Address;
use alloy::providers::RootProvider;
use alloy_chains::Chain;
use alloy_eip1193::{Eip1193, Eip1193Ext, Eip1193Signer, JsEip1193Provider};
use async_trait::async_trait;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

use super::{
    ConnectInfo, ConnectorLifecycle, ConnectorEvents, ConnectorMetadata, DisconnectInfo,
    IntoAlloyProvider,
};
use crate::LatticeError;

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

/// Injected provider trait for browser wallet extensions.
///
/// Provides access to the raw JavaScript provider object and listener storage.
pub trait InjectedProvider: Send + Sync {
    fn js_provider(&self) -> &JsValue;
    fn listeners(&self) -> &ListenerStorage;
}

/// EIP-1193 event subscription trait.
///
/// Provides methods to subscribe to provider events as defined by EIP-1193.
pub trait Eip1193Events: InjectedProvider {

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

    fn remove_all_listeners(&self) {
        // Use try_borrow_mut to avoid panic if already borrowed (e.g., during event callback)
        let mut listeners = match self.listeners().try_borrow_mut() {
            Ok(l) => l,
            Err(_) => {
                tracing::warn!(target: "lattice::eip1193", "listeners already borrowed, skipping remove_all_listeners");
                return;
            }
        };

        // Some providers don't implement removeListener (EIP-1193 spec is optional here)
        // Check if the method exists and is a function before calling it
        let provider = self.js_provider();
        let remove_listener_fn = js_sys::Reflect::get(provider, &JsValue::from_str("removeListener"))
            .ok()
            .filter(|v| v.is_function());

        if remove_listener_fn.is_none() {
            tracing::debug!(target: "lattice::eip1193", "provider does not support removeListener, clearing handles only");
            // Just drop the closures, they'll be garbage collected
            listeners.clear();
            return;
        }

        let provider_ref: &JsEip1193Provider = provider.unchecked_ref();
        for handle in listeners.drain(..) {
            provider_ref.remove_listener(handle.event, handle.closure.as_ref().unchecked_ref());
        }
    }

    fn add_listener(&self, event: &'static str, closure: Closure<dyn FnMut(JsValue)>) {
        let provider: &JsEip1193Provider = self.js_provider().unchecked_ref();
        provider.on(event, closure.as_ref().unchecked_ref());
        self.listeners().borrow_mut().push(EventHandle { event, closure });
    }
}

// Blanket impl: any InjectedProvider automatically gets Eip1193Events
impl<T: InjectedProvider> Eip1193Events for T {}

/// Trait for EIP-1193 injected provider connectors.
///
/// Composes `InjectedProvider`, `Eip1193Events`, and `ConnectorMetadata`.
/// Implementors get blanket implementations for `IntoAlloyProvider` and `ConnectorLifecycle`.
pub trait Eip1193Connector: InjectedProvider + Eip1193Events + ConnectorMetadata {}

// Blanket impl: any type with InjectedProvider + ConnectorMetadata is an Eip1193Connector
impl<T: InjectedProvider + ConnectorMetadata> Eip1193Connector for T {}

impl<T: Eip1193Connector> IntoAlloyProvider for T {
    fn provider(&self) -> RootProvider<Ethereum> {
        let eip1193 = Eip1193::new(self.js_provider().clone());
        RootProvider::new(eip1193.into_client())
    }

    fn eip1193(&self) -> Eip1193 {
        Eip1193::new(self.js_provider().clone())
    }

    fn signer(&self) -> Option<Eip1193Signer> {
        self.eip1193().signer().ok()
    }
}

#[async_trait(?Send)]
impl<T: Eip1193Connector> ConnectorLifecycle for T {
    async fn connect(&self) -> Result<Address, LatticeError> {
        let accounts = IntoAlloyProvider::provider(self).request_accounts().await.map_err(|e| {
            LatticeError::provider(format!("Failed to request accounts: {:?}", e))
        })?;

        accounts
            .first()
            .copied()
            .ok_or_else(|| LatticeError::provider("No accounts returned"))
    }

    async fn reconnect(&self) -> Result<Address, LatticeError> {
        let accounts = self.accounts().await?;
        accounts.first().copied().ok_or(LatticeError::NotConnected)
    }

    async fn disconnect(&self) -> Result<(), LatticeError> {
        ConnectorEvents::remove_all_listeners(self);
        Ok(())
    }
}

// Blanket impl: Eip1193Connector provides ConnectorEvents by delegating to Eip1193Events
impl<T: Eip1193Connector> ConnectorEvents for T {
    fn on_accounts_changed(&self, callback: Box<dyn Fn(Vec<Address>) + 'static>) {
        Eip1193Events::on_accounts_changed(self, move |accounts| callback(accounts));
    }

    fn on_chain_changed(&self, callback: Box<dyn Fn(Chain) + 'static>) {
        Eip1193Events::on_chain_changed(self, move |chain| callback(chain));
    }

    fn on_disconnect(&self, callback: Box<dyn Fn(DisconnectInfo) + 'static>) {
        // Map EIP-1193 ProviderRpcError to generic DisconnectInfo
        Eip1193Events::on_disconnect(self, move |err| {
            callback(DisconnectInfo {
                code: Some(err.code),
                message: Some(err.message),
            });
        });
    }

    fn on_connect(&self, callback: Box<dyn Fn(ConnectInfo) + 'static>) {
        // Map EIP-1193 ProviderConnectInfo to generic ConnectInfo
        Eip1193Events::on_connect(self, move |info| {
            callback(ConnectInfo { chain: info.chain });
        });
    }

    fn remove_all_listeners(&self) {
        Eip1193Events::remove_all_listeners(self);
    }
}
