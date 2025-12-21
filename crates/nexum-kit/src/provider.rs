//! Provider utilities and re-exports.
//!
//! This module re-exports EIP-1193 functionality and provider layers.

use alloy::providers::ProviderBuilder;
use wasm_bindgen::JsValue;

// Re-export EIP-1193 functionality from alloy-eip1193 crate
pub use alloy_eip1193::{
    Eip1193Transport,
    Eip1193Signer,
    ChainConfig,
    ext::Eip1193,
};

// Re-export provider layers from lattice-core
pub use lattice_core::provider::{CacheLayer, CacheProvider, SharedCache};
pub use lattice_core::provider::{DeduplicationProviderLayer, DeduplicationProvider};

/// Create an HTTP provider for the given RPC URL
///
/// This function creates an Alloy provider that can be used for read operations
/// against an Ethereum RPC endpoint. Reqwest automatically uses WASM-compatible
/// HTTP when compiled for wasm32 targets.
///
/// For signing operations, we'll use the browser wallet's native signing
/// capabilities via window.ethereum.
pub async fn create_http_provider(rpc_url: &str) -> Result<impl alloy::providers::Provider + Clone, JsValue> {
    ProviderBuilder::new()
        .connect(rpc_url)
        .await
        .map_err(|e| JsValue::from_str(&format!("Failed to connect to provider: {:?}", e)))
}
