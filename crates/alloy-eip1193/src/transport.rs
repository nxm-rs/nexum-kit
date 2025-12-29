//! Tower [`Service`] implementation for [`Eip1193`].

use alloy::transports::{TransportError, TransportErrorKind};
use alloy_json_rpc::{RequestPacket, ResponsePacket};
use futures_utils_wasm::BoxFuture;
use std::task::{Context, Poll};
use tower::Service;

use crate::Eip1193;

impl Service<RequestPacket> for Eip1193 {
    type Response = ResponsePacket;
    type Error = TransportError;
    type Future = BoxFuture<'static, Result<ResponsePacket, TransportError>>;

    fn poll_ready(&mut self, _cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, req: RequestPacket) -> Self::Future {
        let this = self.clone();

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
                .filter(|v| !v.is_null())
                .cloned()
                .unwrap_or(serde_json::Value::Array(vec![]));

            let id = request_value
                .get("id")
                .and_then(|v| v.as_u64())
                .ok_or_else(|| TransportErrorKind::custom_str("Missing id"))?;

            let response = this
                .request_raw(method, params, id)
                .await
                .map_err(|e| e.into_transport_error())?;

            serde_json::from_value(response)
                .map_err(|e| TransportErrorKind::custom_str(&e.to_string()))
        })
    }
}
