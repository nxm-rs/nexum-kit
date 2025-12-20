use crate::account::account_connector::{
    AccountConnector, ConnectorMetadata, DownloadUrls, ConnectionMethod,
};
use crate::account::connector::{get_injected_provider, is_metamask, ProviderFlag};
use crate::config::AccountError;
use crate::provider::Eip1193;
use alloy::primitives::Address;
use alloy::providers::{Provider, RootProvider};
use alloy::network::Ethereum;
use alloy_eip1193::Eip1193Transport;
use async_trait::async_trait;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

/// MetaMask wallet connector
///
/// Implements connection to MetaMask via browser extension (window.ethereum)
#[derive(Debug)]
pub struct MetaMaskConnector {
    metadata: ConnectorMetadata,
}

impl MetaMaskConnector {
    pub fn new() -> Self {
        Self {
            metadata: ConnectorMetadata {
                id: "metamask".to_string(),
                name: "MetaMask".to_string(),
                rdns: Some("io.metamask".to_string()),
                // MetaMask fox icon (simplified SVG as data URL)
                icon_url: "data:image/svg+xml;base64,PHN2ZyB3aWR0aD0iMzIiIGhlaWdodD0iMzIiIHZpZXdCb3g9IjAgMCAzMiAzMiIgZmlsbD0ibm9uZSIgeG1sbnM9Imh0dHA6Ly93d3cudzMub3JnLzIwMDAvc3ZnIj4KPHJlY3Qgd2lkdGg9IjMyIiBoZWlnaHQ9IjMyIiBmaWxsPSIjRjY4NTFBIi8+Cjwvc3ZnPgo=".to_string(),
                icon_background: "#fff".to_string(),
                icon_accent: Some("#f6851a".to_string()),
                download_urls: Some(DownloadUrls {
                    chrome: Some("https://chrome.google.com/webstore/detail/metamask/nkbihfbeogaeaoehlefnkodbefgpgknn".to_string()),
                    firefox: Some("https://addons.mozilla.org/en-US/firefox/addon/ether-metamask/".to_string()),
                    browser_extension: Some("https://metamask.io/download/".to_string()),
                    ..Default::default()
                }),
            },
        }
    }

    /// Get the ethereum provider object
    fn get_ethereum(&self) -> Option<JsValue> {
        get_injected_provider(Some(ProviderFlag::IsMetaMask), None)
    }
}

impl Default for MetaMaskConnector {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait(?Send)]
impl AccountConnector for MetaMaskConnector {
    fn metadata(&self) -> &ConnectorMetadata {
        &self.metadata
    }

    fn is_installed(&self) -> bool {
        if let Some(ethereum) = self.get_ethereum() {
            is_metamask(&ethereum)
        } else {
            false
        }
    }

    fn provider(&self) -> Option<JsValue> {
        self.get_ethereum()
    }

    async fn connect(&self) -> Result<Address, AccountError> {
        let ethereum = self
            .get_ethereum()
            .ok_or_else(|| AccountError::NotInstalled {
                connector_name: "MetaMask".to_string(),
            })?;

        // Use modern RpcClient + Provider pattern with Eip1193 trait
        let transport = Eip1193Transport::new(ethereum);
        let client = transport.into_client();
        let provider = RootProvider::<Ethereum>::new(client);

        let accounts = provider.request_accounts().await
            .map_err(|e| AccountError::provider(format!("Failed to request accounts: {:?}", e)))?;

        let address = accounts
            .first()
            .copied()
            .ok_or_else(|| AccountError::provider("No accounts returned from MetaMask"))?;

        log::info!("MetaMask connected: {:?}", address);

        Ok(address)
    }

    async fn reconnect(&self) -> Result<Address, AccountError> {
        // Try to get accounts without prompting
        let ethereum = self
            .get_ethereum()
            .ok_or_else(|| AccountError::NotInstalled {
                connector_name: "MetaMask".to_string(),
            })?;

        let transport = Eip1193Transport::new(ethereum);
        let client = transport.into_client();
        let provider = RootProvider::<Ethereum>::new(client);

        // eth_accounts doesn't prompt, unlike eth_requestAccounts
        let accounts = provider.get_accounts().await
            .map_err(|e| AccountError::provider(format!("Failed to get accounts: {:?}", e)))?;

        accounts
            .first()
            .copied()
            .ok_or_else(|| AccountError::NotConnected)
    }

    async fn disconnect(&self) -> Result<(), AccountError> {
        // MetaMask doesn't have a programmatic disconnect method
        // The user must disconnect through the MetaMask UI
        log::info!("MetaMask disconnect requested (manual disconnect required)");
        Ok(())
    }

    async fn accounts(&self) -> Result<Vec<Address>, AccountError> {
        let ethereum = self
            .get_ethereum()
            .ok_or(AccountError::NotConnected)?;

        let transport = Eip1193Transport::new(ethereum);
        let client = transport.into_client();
        let provider = RootProvider::<Ethereum>::new(client);

        provider.get_accounts().await
            .map_err(|e| AccountError::provider(format!("Failed to get accounts: {:?}", e)))
    }

    async fn chain_id(&self) -> Result<u64, AccountError> {
        let ethereum = self
            .get_ethereum()
            .ok_or(AccountError::NotConnected)?;

        // Call eth_chainId
        let request_obj = js_sys::Object::new();
        js_sys::Reflect::set(&request_obj, &"method".into(), &"eth_chainId".into())
            .map_err(|e| AccountError::provider(format!("Failed to create request: {:?}", e)))?;
        js_sys::Reflect::set(&request_obj, &"params".into(), &js_sys::Array::new())
            .map_err(|e| AccountError::provider(format!("Failed to set params: {:?}", e)))?;

        let request_fn = js_sys::Reflect::get(&ethereum, &"request".into())
            .map_err(|e| AccountError::provider(format!("Failed to get request fn: {:?}", e)))?;
        let request_fn = request_fn
            .dyn_into::<js_sys::Function>()
            .map_err(|_| AccountError::provider("request is not a function"))?;

        let promise = request_fn
            .call1(&ethereum, &request_obj)
            .map_err(AccountError::from)?;
        let promise = promise
            .dyn_into::<js_sys::Promise>()
            .map_err(|_| AccountError::provider("Result is not a promise"))?;

        let result = wasm_bindgen_futures::JsFuture::from(promise).await
            .map_err(AccountError::from)?;

        let chain_id_hex = result.as_string()
            .ok_or_else(|| AccountError::provider("Chain ID is not a string"))?;

        crate::account::account_connector::parse_chain_id(&chain_id_hex)
    }

    fn preferred_method(&self) -> ConnectionMethod {
        if self.is_installed() {
            ConnectionMethod::Injected
        } else {
            // Fall back to WalletConnect QR code if not installed
            ConnectionMethod::WalletConnect
        }
    }

    fn mobile_uri(&self, wc_uri: &str) -> Option<String> {
        // MetaMask mobile deep link
        Some(format!("https://metamask.app.link/wc?uri={}", urlencoding::encode(wc_uri)))
    }

    fn qr_code_uri(&self, wc_uri: &str) -> Option<String> {
        // For QR code, return the WalletConnect URI wrapped in MetaMask deep link
        Some(format!("https://metamask.app.link/wc?uri={}", urlencoding::encode(wc_uri)))
    }
}
