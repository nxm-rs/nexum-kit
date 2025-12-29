//! [EIP-1193] provider for Alloy in WASM environments.
//!
//! [EIP-1193]: https://eips.ethereum.org/EIPS/eip-1193

#![cfg(all(target_family = "wasm", target_os = "unknown"))]
#![warn(missing_docs)]

mod error;
mod provider;
mod signer;
mod transport;

pub use error::Eip1193Error;
pub use provider::Eip1193Provider;
pub use signer::Eip1193Signer;

use std::cell::Cell;
use std::rc::Rc;

use alloy::network::Network;
use alloy::primitives::{Address, ChainId};
use alloy::providers::Provider;
use alloy::transports::{TransportErrorKind, TransportResult};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

#[wasm_bindgen]
extern "C" {
    /// Raw EIP-1193 provider interface from JavaScript.
    ///
    /// This represents `window.ethereum` or any EIP-1193 compatible provider.
    /// The type extends `js_sys::Object` so it can be cast from any JS object.
    #[wasm_bindgen(extends = js_sys::Object)]
    #[derive(Clone, Debug)]
    pub type JsEip1193Provider;

    /// Submits an RPC request to the provider.
    ///
    /// Takes an object with `method` (string) and optional `params` (array).
    /// Returns a Promise that resolves to the RPC result.
    #[wasm_bindgen(method, catch)]
    fn request(this: &JsEip1193Provider, args: &js_sys::Object) -> Result<js_sys::Promise, JsValue>;

    /// Registers an event listener on the provider.
    #[wasm_bindgen(method)]
    pub fn on(this: &JsEip1193Provider, event: &str, handler: &js_sys::Function);

    /// Removes an event listener from the provider.
    #[wasm_bindgen(method, js_name = "removeListener")]
    pub fn remove_listener(this: &JsEip1193Provider, event: &str, handler: &js_sys::Function);
}

/// [EIP-1193] provider wrapper.
///
/// Wraps `window.ethereum` and provides:
/// - JSON-RPC transport via [`tower::Service`]
/// - Provider layer via [`ProviderLayer`](alloy::providers::ProviderLayer)
/// - Message signing via [`Eip1193Signer`]
/// - Shared state for current address and chain ID
///
/// # State Management
///
/// The provider maintains shared state for the current address and chain ID.
/// When cloned, all copies share the same state. Use the setters to update
/// state from event handlers:
///
/// ```ignore
/// eip1193.set_address(Some(address));
/// eip1193.set_chain_id(Some(chain_id));
/// ```
///
/// # Example
///
/// ```ignore
/// use alloy::providers::ProviderBuilder;
/// use alloy_eip1193::Eip1193;
///
/// // Hybrid mode: reads via RPC, transactions via wallet
/// let provider = ProviderBuilder::new()
///     .layer(Eip1193::from_window()?)
///     .connect_http("https://eth.merkle.io".parse()?);
///
/// // Full EIP-1193 mode
/// let provider = ProviderBuilder::new()
///     .connect(Eip1193::from_window()?);
/// ```
///
/// [EIP-1193]: https://eips.ethereum.org/EIPS/eip-1193
#[derive(Clone)]
pub struct Eip1193 {
    provider: JsEip1193Provider,
    address: Rc<Cell<Option<Address>>>,
    chain_id: Rc<Cell<Option<ChainId>>>,
}

unsafe impl Send for Eip1193 {}
unsafe impl Sync for Eip1193 {}

impl std::fmt::Debug for Eip1193 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Eip1193").finish()
    }
}

impl Eip1193 {
    /// Creates a new provider from a JavaScript EIP-1193 provider object.
    pub fn new(provider: JsValue) -> Self {
        Self {
            provider: provider.unchecked_into(),
            address: Rc::new(Cell::new(None)),
            chain_id: Rc::new(Cell::new(None)),
        }
    }

    /// Creates a provider from `window.ethereum`.
    pub fn from_window() -> Result<Self, Eip1193Error> {
        let window =
            web_sys::window().ok_or_else(|| Eip1193Error::JsError("No window object".into()))?;

        let ethereum = js_sys::Reflect::get(&window, &JsValue::from_str("ethereum"))
            .map_err(Eip1193Error::from)?;

        if ethereum.is_undefined() || ethereum.is_null() {
            return Err(Eip1193Error::JsError("No ethereum provider".into()));
        }

        Ok(Self::new(ethereum))
    }

    /// Returns a reference to the underlying JavaScript provider.
    pub fn js_provider(&self) -> &JsEip1193Provider {
        &self.provider
    }

    /// Returns a reference to the underlying ethereum object as a JsValue.
    pub fn ethereum(&self) -> &JsValue {
        self.provider.as_ref()
    }

    /// Returns the current address.
    pub fn address(&self) -> Option<Address> {
        self.address.get()
    }

    /// Sets the current address.
    ///
    /// Call this from `accountsChanged` event handlers to keep state in sync.
    /// Once set, the address persists until the provider is dropped.
    pub fn set_address(&self, address: Address) {
        self.address.set(Some(address));
    }

    /// Returns the current chain ID.
    pub fn chain_id(&self) -> Option<ChainId> {
        self.chain_id.get()
    }

    /// Sets the current chain ID.
    ///
    /// Call this from `chainChanged` event handlers to keep state in sync.
    /// Once set, the chain ID persists until the provider is dropped.
    pub fn set_chain_id(&self, chain_id: ChainId) {
        self.chain_id.set(Some(chain_id));
    }

    /// Creates an [`RpcClient`](alloy::rpc::client::RpcClient).
    pub fn into_client(self) -> alloy::rpc::client::RpcClient {
        alloy::rpc::client::RpcClient::new(self, true)
    }

    /// Creates a signer that uses this provider's shared state.
    ///
    /// The signer reads the current address and chain ID from this provider.
    /// When state is updated via `set_address` or `set_chain_id`, the signer
    /// automatically reflects those changes.
    ///
    /// # Errors
    ///
    /// Returns an error if address or chain ID has not been set on this provider.
    /// Call `set_address` and `set_chain_id` before creating a signer.
    pub fn signer(&self) -> Result<Eip1193Signer, Eip1193Error> {
        if self.address.get().is_none() {
            return Err(Eip1193Error::NotConnected);
        }
        if self.chain_id.get().is_none() {
            return Err(Eip1193Error::NoChainId);
        }
        Ok(Eip1193Signer::new(self.clone()))
    }

    /// Makes a typed RPC request.
    pub async fn request<P, R>(&self, method: &str, params: P) -> Result<R, Eip1193Error>
    where
        P: Serialize,
        R: for<'de> Deserialize<'de>,
    {
        let result = self.request_js(method, params).await?;
        serde_wasm_bindgen::from_value(result)
            .map_err(|e| Eip1193Error::SerializationError(e.to_string()))
    }

    /// Makes an RPC request and returns the raw JsValue result.
    pub async fn request_js<P>(&self, method: &str, params: P) -> Result<JsValue, Eip1193Error>
    where
        P: Serialize,
    {
        let args = js_sys::Object::new();

        js_sys::Reflect::set(&args, &"method".into(), &method.into())
            .map_err(Eip1193Error::from)?;

        let params_js = serde_wasm_bindgen::to_value(&params)
            .map_err(|e| Eip1193Error::SerializationError(e.to_string()))?;
        js_sys::Reflect::set(&args, &"params".into(), &params_js)
            .map_err(Eip1193Error::from)?;

        let promise = self.provider.request(&args).map_err(Eip1193Error::from)?;

        JsFuture::from(promise).await.map_err(Eip1193Error::from)
    }

    pub(crate) async fn request_raw<P>(
        &self,
        method: &str,
        params: P,
        id: u64,
    ) -> Result<serde_json::Value, Eip1193Error>
    where
        P: Serialize,
    {
        let result = self.request_js(method, params).await?;

        let result_value: serde_json::Value = serde_wasm_bindgen::from_value(result)
            .map_err(|e| Eip1193Error::SerializationError(e.to_string()))?;

        Ok(serde_json::json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": result_value
        }))
    }
}

/// [EIP-1193] provider extension trait.
///
/// [EIP-1193]: https://eips.ethereum.org/EIPS/eip-1193
#[async_trait(?Send)]
pub trait Eip1193Ext<N: Network>: Send + Sync {
    /// Requests wallet accounts, prompting user authorization if needed.
    async fn request_accounts(&self) -> TransportResult<Vec<Address>>;

    /// Returns already-authorized accounts without prompting.
    async fn accounts(&self) -> TransportResult<Vec<Address>>;
}

#[async_trait(?Send)]
impl<N, P> Eip1193Ext<N> for P
where
    N: Network,
    P: Provider<N>,
{
    async fn request_accounts(&self) -> TransportResult<Vec<Address>> {
        let accounts: Vec<String> = self.client().request("eth_requestAccounts", ()).await?;
        parse_addresses(accounts)
    }

    async fn accounts(&self) -> TransportResult<Vec<Address>> {
        let accounts: Vec<String> = self.client().request("eth_accounts", ()).await?;
        parse_addresses(accounts)
    }
}

fn parse_addresses(accounts: Vec<String>) -> TransportResult<Vec<Address>> {
    accounts
        .into_iter()
        .map(|s| {
            s.parse()
                .map_err(|_| TransportErrorKind::custom_str("Invalid address format"))
        })
        .collect()
}

/// Common imports.
pub mod prelude {
    pub use crate::{Eip1193, Eip1193Error, Eip1193Ext, Eip1193Signer, JsEip1193Provider};

    /// Formats a transport error into a user-friendly message.
    pub fn format_transport_error(err: &alloy::transports::TransportError) -> String {
        if let Some(eip1193_err) = crate::Eip1193Error::from_transport_error(err) {
            eip1193_err.user_message()
        } else {
            err.to_string()
        }
    }
}
