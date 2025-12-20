//! EIP-1193: Ethereum Provider JavaScript API
//!
//! This module provides traits for connectors that implement the EIP-1193 standard.
//! EIP-1193 defines how dApps interact with Ethereum providers (like MetaMask)
//! via the `window.ethereum` object.
//!
//! Only injected providers (browser extensions) implement `Eip1193Provider`.
//! Hardware wallets, WalletConnect, and other connectors use different protocols.
//!
//! See: https://eips.ethereum.org/EIPS/eip-1193

use alloy::primitives::Address;
use async_trait::async_trait;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

use crate::config::AccountError;

// ============================================================================
// Request Helpers
// ============================================================================

/// Call an EIP-1193 provider method and return the result
///
/// This is the primary helper for making RPC calls to an EIP-1193 provider.
/// It handles the boilerplate of creating the request object, calling
/// the provider's request method, and awaiting the promise.
pub async fn request(
    provider: &JsValue,
    method: &str,
    params: serde_json::Value,
) -> Result<JsValue, AccountError> {
    let request_obj = js_sys::Object::new();

    js_sys::Reflect::set(&request_obj, &"method".into(), &method.into())
        .map_err(|e| AccountError::provider(format!("Failed to set method: {:?}", e)))?;

    let params_js = serde_wasm_bindgen::to_value(&params)
        .map_err(|e| AccountError::provider(format!("Failed to serialize params: {:?}", e)))?;
    js_sys::Reflect::set(&request_obj, &"params".into(), &params_js)
        .map_err(|e| AccountError::provider(format!("Failed to set params: {:?}", e)))?;

    let request_fn = js_sys::Reflect::get(provider, &"request".into())
        .map_err(|e| AccountError::provider(format!("Failed to get request fn: {:?}", e)))?;
    let request_fn = request_fn
        .dyn_into::<js_sys::Function>()
        .map_err(|_| AccountError::provider("request is not a function"))?;

    let promise = request_fn
        .call1(provider, &request_obj)
        .map_err(AccountError::from)?;
    let promise = promise
        .dyn_into::<js_sys::Promise>()
        .map_err(|_| AccountError::provider("Result is not a promise"))?;

    wasm_bindgen_futures::JsFuture::from(promise)
        .await
        .map_err(AccountError::from)
}

/// Call an EIP-1193 provider method with no return value
pub async fn request_void(
    provider: &JsValue,
    method: &str,
    params: serde_json::Value,
) -> Result<(), AccountError> {
    request(provider, method, params).await?;
    Ok(())
}

/// Call an EIP-1193 provider method with no parameters
pub async fn request_no_params(
    provider: &JsValue,
    method: &str,
) -> Result<JsValue, AccountError> {
    request(provider, method, serde_json::json!([])).await
}

/// Parse a hex chain ID string (0x prefixed) to u64
pub fn parse_chain_id(hex_str: &str) -> Result<u64, AccountError> {
    let hex_str = hex_str.trim_start_matches("0x");
    u64::from_str_radix(hex_str, 16)
        .map_err(|e| AccountError::provider(format!("Failed to parse chain ID: {}", e)))
}

/// Format a chain ID as a hex string with 0x prefix
pub fn format_chain_id(chain_id: u64) -> String {
    format!("0x{:x}", chain_id)
}

// ============================================================================
// Eip1193Provider Trait
// ============================================================================

/// Trait for connectors that provide an EIP-1193 compatible provider
///
/// This trait should be implemented by injected providers (browser extensions)
/// that expose a `window.ethereum`-style provider object. It is NOT implemented
/// by hardware wallets, WalletConnect, or other non-injected connectors.
///
/// Implementors get automatic access to `Eip1193ProviderExt`, `Eip3326SwitchChain`,
/// and `Eip3085AddChain` via blanket implementations.
pub trait Eip1193Provider: Send + Sync {
    /// Get the raw EIP-1193 provider object (window.ethereum or equivalent)
    fn eip1193_provider(&self) -> Option<JsValue>;
}

/// Extension trait for core EIP-1193 RPC methods
///
/// Provides common Ethereum JSON-RPC methods that are part of the base
/// EIP-1193 specification.
#[async_trait(?Send)]
pub trait Eip1193ProviderExt: Eip1193Provider {
    /// Get current chain ID via eth_chainId
    async fn eth_chain_id(&self) -> Result<u64, AccountError> {
        let provider = self.eip1193_provider()
            .ok_or(AccountError::NotConnected)?;

        let result = request_no_params(&provider, "eth_chainId").await?;

        let chain_id_hex = result.as_string()
            .ok_or_else(|| AccountError::provider("Chain ID is not a string"))?;

        parse_chain_id(&chain_id_hex)
    }
}

// Blanket implementation for all Eip1193Provider types
impl<T: Eip1193Provider + ?Sized> Eip1193ProviderExt for T {}

// ============================================================================
// Eip1193Events Trait
// ============================================================================

/// Trait for EIP-1193 event subscriptions
///
/// EIP-1193 defines several events that providers emit:
/// - `accountsChanged`: Emitted when accounts change
/// - `chainChanged`: Emitted when the chain changes
/// - `connect`: Emitted when the provider connects
/// - `disconnect`: Emitted when the provider disconnects
///
/// Not all providers emit all events consistently.
pub trait Eip1193Events: Eip1193Provider {
    /// Subscribe to account changes
    fn on_accounts_changed(&self, callback: Box<dyn Fn(Vec<Address>) + 'static>);

    /// Subscribe to chain changes
    fn on_chain_changed(&self, callback: Box<dyn Fn(u64) + 'static>);

    /// Subscribe to disconnect events
    fn on_disconnect(&self, callback: Box<dyn Fn() + 'static>);

    /// Subscribe to connect events
    fn on_connect(&self, callback: Box<dyn Fn(u64) + 'static>);

    /// Remove all event listeners (for cleanup)
    fn remove_all_listeners(&self);
}

/// Helper to subscribe to an EIP-1193 event
///
/// This handles the boilerplate of getting the `on` function and
/// registering a closure as an event listener.
pub fn subscribe_event<F>(provider: &JsValue, event: &str, callback: F)
where
    F: FnMut(JsValue) + 'static,
{
    let closure = Closure::wrap(Box::new(callback) as Box<dyn FnMut(JsValue)>);

    if let Ok(on_fn) = js_sys::Reflect::get(provider, &"on".into()) {
        if let Ok(on_fn) = on_fn.dyn_into::<js_sys::Function>() {
            let _ = on_fn.call2(
                provider,
                &event.into(),
                closure.as_ref().unchecked_ref(),
            );
        }
    }

    // Leak the closure to keep it alive
    // TODO: Track closures for proper cleanup in remove_all_listeners
    closure.forget();
}
