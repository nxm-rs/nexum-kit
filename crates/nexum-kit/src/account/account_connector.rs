//! Account connector traits
//!
//! Provides the core `AccountConnector` trait and extension traits for
//! connecting to Ethereum accounts from various sources (browser extensions,
//! hardware wallets, WalletConnect, etc.)

use alloy::primitives::Address;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::fmt::Debug;
use wasm_bindgen::JsValue;

use crate::config::{AccountError, ChainConfig};

// ============================================================================
// Metadata Types
// ============================================================================

/// Download URLs for different platforms
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DownloadUrls {
    pub android: Option<String>,
    pub ios: Option<String>,
    pub mobile: Option<String>,
    pub chrome: Option<String>,
    pub firefox: Option<String>,
    pub edge: Option<String>,
    pub safari: Option<String>,
    pub browser_extension: Option<String>,
    pub desktop: Option<String>,
}

/// Connector metadata - describes an account source's identity and download links
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectorMetadata {
    /// Unique identifier (e.g., "metamask", "ledger", "trezor")
    pub id: String,
    /// Display name (e.g., "MetaMask", "Ledger", "Trezor")
    pub name: String,
    /// EIP-6963 Reverse DNS namespace (e.g., "io.metamask")
    pub rdns: Option<String>,
    /// Icon URL or data URL
    pub icon_url: String,
    /// Icon background color (hex)
    pub icon_background: String,
    /// Accent color (hex)
    pub icon_accent: Option<String>,
    /// Download URLs for various platforms
    pub download_urls: Option<DownloadUrls>,
}

/// Connection method for an account source
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionMethod {
    /// Direct injection (browser extension)
    Injected,
    /// WalletConnect via QR code
    WalletConnect,
    /// Mobile deep linking
    MobileDeepLink,
    /// Hardware wallet (USB/Bluetooth)
    Hardware,
}

// ============================================================================
// Core AccountConnector Trait (dyn-compatible)
// ============================================================================

/// Core trait for account connectors
///
/// This trait is dyn-compatible, allowing connectors to be stored as
/// `Arc<dyn AccountConnector>`. Uses `async_trait` for async method support.
///
/// Account sources include:
/// - **Hardware**: Trezor, Ledger, Keycard (via USB/Bluetooth bridges)
/// - **Software**: Browser extensions (MetaMask, Rainbow), keystores
/// - **Mobile**: WalletConnect, mobile deep links
///
/// Note: We use `?Send` for async methods since WASM is single-threaded,
/// but require `Send + Sync` on the trait itself for storage in Leptos signals.
#[async_trait(?Send)]
pub trait AccountConnector: Debug + Send + Sync {
    /// Get connector metadata (id, name, icon, etc.)
    fn metadata(&self) -> &ConnectorMetadata;

    /// Check if the account source is available (e.g., extension installed)
    fn is_installed(&self) -> bool;

    /// Get the raw EIP-1193 provider object (window.ethereum or equivalent)
    ///
    /// Returns `None` for non-injected connectors (hardware wallets, etc.)
    fn provider(&self) -> Option<JsValue>;

    /// Request connection to the account source
    ///
    /// Returns the primary account address on success.
    async fn connect(&self) -> Result<Address, AccountError>;

    /// Attempt silent reconnection (for auto-reconnect on page load)
    ///
    /// Unlike `connect()`, this should not show any UI prompts.
    /// Returns an error if reconnection isn't possible.
    async fn reconnect(&self) -> Result<Address, AccountError> {
        // Default: just try to connect
        // Implementations can override for silent reconnection
        self.connect().await
    }

    /// Disconnect from the account source
    async fn disconnect(&self) -> Result<(), AccountError>;

    /// Get all connected account addresses
    async fn accounts(&self) -> Result<Vec<Address>, AccountError>;

    /// Get the current chain ID from the account source
    async fn chain_id(&self) -> Result<u64, AccountError>;

    /// Get the preferred connection method
    fn preferred_method(&self) -> ConnectionMethod {
        if self.is_installed() {
            ConnectionMethod::Injected
        } else {
            ConnectionMethod::WalletConnect
        }
    }

    /// Get mobile deep link URI if supported
    fn mobile_uri(&self, _wc_uri: &str) -> Option<String> {
        None
    }

    /// Get QR code URI for WalletConnect if supported
    fn qr_code_uri(&self, wc_uri: &str) -> Option<String> {
        Some(wc_uri.to_string())
    }
}

// ============================================================================
// AccountConnectorExt - Chain Operations (Extension Trait)
// ============================================================================

/// Extension trait for chain operations
///
/// Provides methods for switching chains and adding new chains.
/// Has default implementations using EIP-3326 and EIP-3085.
#[async_trait(?Send)]
pub trait AccountConnectorExt: AccountConnector {
    /// Request chain switch (EIP-3326: wallet_switchEthereumChain)
    async fn switch_chain(&self, chain_id: u64) -> Result<(), AccountError> {
        let provider = self.provider()
            .ok_or(AccountError::NotConnected)?;

        let params = serde_json::json!([{
            "chainId": format!("0x{:x}", chain_id)
        }]);

        call_provider_method(&provider, "wallet_switchEthereumChain", params).await
    }

    /// Add a new chain to the account source (EIP-3085: wallet_addEthereumChain)
    async fn add_chain(&self, chain: &ChainConfig) -> Result<(), AccountError> {
        let provider = self.provider()
            .ok_or(AccountError::NotConnected)?;

        let params = serde_json::json!([chain.to_add_chain_params()]);

        call_provider_method(&provider, "wallet_addEthereumChain", params).await
    }

    /// Switch to chain, adding it first if not present
    async fn switch_or_add_chain(&self, chain: &ChainConfig) -> Result<(), AccountError> {
        match self.switch_chain(chain.id()).await {
            Ok(()) => Ok(()),
            Err(AccountError::ChainNotSupported { .. }) => {
                self.add_chain(chain).await?;
                self.switch_chain(chain.id()).await
            }
            Err(e) => Err(e),
        }
    }
}

// Blanket implementation for all AccountConnector types
impl<T: AccountConnector + ?Sized> AccountConnectorExt for T {}

// ============================================================================
// AccountConnectorEvents - Event Subscriptions (Optional)
// ============================================================================

/// Trait for connectors that support event subscriptions
///
/// Not all connectors support events (e.g., some hardware wallets).
/// This is a separate trait to keep AccountConnector simpler.
pub trait AccountConnectorEvents: AccountConnector {
    /// Subscribe to account changes
    fn on_accounts_changed(&self, callback: Box<dyn Fn(Vec<Address>) + 'static>);

    /// Subscribe to chain changes
    fn on_chain_changed(&self, callback: Box<dyn Fn(u64) + 'static>);

    /// Subscribe to disconnect events
    fn on_disconnect(&self, callback: Box<dyn Fn() + 'static>);

    /// Remove all event listeners (for cleanup)
    fn remove_listeners(&self);
}

// ============================================================================
// Helper Functions
// ============================================================================

/// Call a provider method via EIP-1193 request
async fn call_provider_method(
    provider: &JsValue,
    method: &str,
    params: serde_json::Value,
) -> Result<(), AccountError> {
    use wasm_bindgen::JsCast;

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
        .map_err(|e| AccountError::from(e))?;
    let promise = promise
        .dyn_into::<js_sys::Promise>()
        .map_err(|_| AccountError::provider("Result is not a promise"))?;

    wasm_bindgen_futures::JsFuture::from(promise)
        .await
        .map_err(AccountError::from)?;

    Ok(())
}

/// Parse a hex chain ID string to u64
pub fn parse_chain_id(hex_str: &str) -> Result<u64, AccountError> {
    let hex_str = hex_str.trim_start_matches("0x");
    u64::from_str_radix(hex_str, 16)
        .map_err(|e| AccountError::provider(format!("Failed to parse chain ID: {}", e)))
}
