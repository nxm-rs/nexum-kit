//! NexumKit SIWE Example - Sign-In with Ethereum using Axum backend.
//!
//! This example demonstrates production-ready SIWE authentication with:
//! - Axum server with session management
//! - Server-side signature verification using alloy-siwe
//! - NexumKit frontend with HttpSiweBackend

pub mod app;

#[cfg(feature = "ssr")]
pub mod server;

/// Shared auth types used by both client and server.
pub mod auth {
    use serde::{Deserialize, Serialize};

    /// Response from the nonce endpoint.
    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct NonceResponse {
        pub nonce: String,
    }

    /// Request to verify a SIWE message.
    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct VerifyRequest {
        pub message: String,
        pub signature: String,
    }

    /// Response from the verify endpoint.
    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct VerifyResponse {
        pub success: bool,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub address: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub error: Option<String>,
    }

    /// Response from the /me endpoint.
    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct MeResponse {
        pub authenticated: bool,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub address: Option<String>,
    }
}

/// WASM entry point for CSR mode
#[cfg(feature = "csr")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn main() {
    console_error_panic_hook::set_once();

    // Log immediately to confirm WASM is running
    web_sys::console::log_1(&"[SIWE-WASM] main() called, setting up tracing...".into());

    let config = wasm_tracing::WASMLayerConfigBuilder::new()
        .set_max_level(tracing::Level::DEBUG)
        .set_console_config(wasm_tracing::ConsoleConfig::ReportWithConsoleColor)
        .build();
    wasm_tracing::set_as_global_default_with_config(config);

    web_sys::console::log_1(&"[SIWE-WASM] Mounting app to body...".into());

    // Clear existing body content first
    let document = web_sys::window().unwrap().document().unwrap();
    let body = document.body().unwrap();
    body.set_inner_html("");

    leptos::mount::mount_to_body(app::App);
    web_sys::console::log_1(&"[SIWE-WASM] App mounted!".into());
}
