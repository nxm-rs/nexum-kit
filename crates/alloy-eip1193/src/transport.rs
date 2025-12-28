//! EIP-1193 transport implementation.

use alloy::transports::{TransportError, TransportErrorKind, TransportFut};
use alloy_json_rpc::{RequestPacket, ResponsePacket};
use serde::{Deserialize, Serialize};
use std::task::{Context, Poll};
use tower::Service;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::js_sys;

use crate::error::Eip1193Error;

/// Tower [`Service`] transport for [EIP-1193] browser wallets.
///
/// Wraps `window.ethereum` to provide JSON-RPC transport compatible with Alloy providers.
///
/// [EIP-1193]: https://eips.ethereum.org/EIPS/eip-1193
#[derive(Clone)]
pub struct Eip1193Transport {
    ethereum: JsValue,
}

// WASM is single-threaded
unsafe impl Send for Eip1193Transport {}
unsafe impl Sync for Eip1193Transport {}

impl std::fmt::Debug for Eip1193Transport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Eip1193Transport").finish()
    }
}

impl Eip1193Transport {
    /// Creates a new transport from an ethereum provider object.
    pub fn new(ethereum: JsValue) -> Self {
        Self { ethereum }
    }

    /// Gets the ethereum provider from `window.ethereum`.
    pub fn get_ethereum() -> Result<JsValue, Eip1193Error> {
        let window =
            web_sys::window().ok_or_else(|| Eip1193Error::JsError("No window object".into()))?;

        let ethereum = js_sys::Reflect::get(&window, &JsValue::from_str("ethereum"))
            .map_err(Eip1193Error::from_js_value)?;

        if ethereum.is_undefined() || ethereum.is_null() {
            return Err(Eip1193Error::JsError("No ethereum provider".into()));
        }

        Ok(ethereum)
    }

    /// Returns a reference to the underlying ethereum provider object.
    pub fn ethereum(&self) -> &JsValue {
        &self.ethereum
    }

    /// Converts this transport into an [`RpcClient`](alloy::rpc::client::RpcClient).
    pub fn into_client(self) -> alloy::rpc::client::RpcClient {
        alloy::rpc::client::RpcClient::new(self, true)
    }

    /// Creates an [`RpcClient`](alloy::rpc::client::RpcClient) from `window.ethereum`.
    pub fn client_from_window() -> Result<alloy::rpc::client::RpcClient, Eip1193Error> {
        Ok(Self::new(Self::get_ethereum()?).into_client())
    }

    /// Makes a typed RPC request to the wallet.
    pub async fn request<P, R>(&self, method: &str, params: P) -> Result<R, Eip1193Error>
    where
        P: Serialize,
        R: for<'de> Deserialize<'de>,
    {
        let result = self.request_raw(method, params, 1).await?;
        let result_field = result
            .get("result")
            .ok_or_else(|| Eip1193Error::SerializationError("Missing result".into()))?;
        serde_json::from_value(result_field.clone())
            .map_err(|e| Eip1193Error::SerializationError(e.to_string()))
    }

    async fn request_raw<P>(
        &self,
        method: &str,
        params: P,
        id: u64,
    ) -> Result<serde_json::Value, Eip1193Error>
    where
        P: Serialize,
    {
        let params_json_str = serde_json::to_string(&params)?;
        let params_js = js_sys::JSON::parse(&params_json_str)
            .map_err(|_| Eip1193Error::SerializationError("Failed to parse params".into()))?;

        let request_obj = js_sys::Object::new();
        js_sys::Reflect::set(&request_obj, &"method".into(), &method.into())
            .map_err(Eip1193Error::from_js_value)?;
        js_sys::Reflect::set(&request_obj, &"params".into(), &params_js)
            .map_err(Eip1193Error::from_js_value)?;

        let request_fn = js_sys::Reflect::get(&self.ethereum, &"request".into())
            .map_err(Eip1193Error::from_js_value)?
            .dyn_into::<js_sys::Function>()
            .map_err(Eip1193Error::from_js_value)?;

        let promise = request_fn
            .call1(&self.ethereum, &request_obj)
            .map_err(Eip1193Error::from_js_value)?
            .dyn_into::<js_sys::Promise>()
            .map_err(Eip1193Error::from_js_value)?;

        let result = JsFuture::from(promise)
            .await
            .map_err(Eip1193Error::from_js_value)?;

        let result_json = js_sys::JSON::stringify(&result)
            .map_err(|_| Eip1193Error::SerializationError("Failed to stringify".into()))?
            .as_string()
            .ok_or_else(|| Eip1193Error::SerializationError("Not a string".into()))?;

        let result_value: serde_json::Value = serde_json::from_str(&result_json)?;

        Ok(serde_json::json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": result_value
        }))
    }
}

impl Service<RequestPacket> for Eip1193Transport {
    type Response = ResponsePacket;
    type Error = TransportError;
    type Future = TransportFut<'static>;

    fn poll_ready(&mut self, _cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, req: RequestPacket) -> Self::Future {
        let transport = self.clone();

        Box::pin(async move {
            let request_json = serde_json::to_string(&req)
                .map_err(|e| TransportErrorKind::custom_str(&e.to_string()))?;

            let request_value: serde_json::Value = serde_json::from_str(&request_json)
                .map_err(|e| TransportErrorKind::custom_str(&e.to_string()))?;

            let method = request_value
                .get("method")
                .and_then(|m| m.as_str())
                .ok_or_else(|| TransportErrorKind::custom_str("Missing method"))?;

            let params = request_value
                .get("params")
                .cloned()
                .unwrap_or(serde_json::Value::Array(vec![]));

            let id = request_value.get("id").and_then(|v| v.as_u64()).unwrap_or(0);

            let response = transport
                .request_raw(method, params, id)
                .await
                .map_err(|e| e.into_transport_error())?;

            serde_json::from_value(response)
                .map_err(|e| TransportErrorKind::custom_str(&e.to_string()))
        })
    }
}
