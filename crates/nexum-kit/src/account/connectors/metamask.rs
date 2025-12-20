//! MetaMask wallet connector

use wasm_bindgen::JsValue;

use super::eip1193::{Eip1193Events, InjectedProvider, ListenerStorage};
use crate::account::account_connector::{ConnectionMethod, ConnectorInfo, ConnectorMetadata, DownloadUrls};
use crate::account::injected::{get_injected_provider, is_metamask, ProviderFlag};

/// MetaMask wallet connector.
///
/// Implements `Eip1193Connector` directly with MetaMask-specific detection and metadata.
pub struct MetaMaskConnector {
    provider: JsValue,
    listeners: ListenerStorage,
}

impl std::fmt::Debug for MetaMaskConnector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MetaMaskConnector")
            .field("installed", &self.is_installed())
            .finish()
    }
}

// WASM is single-threaded
unsafe impl Send for MetaMaskConnector {}
unsafe impl Sync for MetaMaskConnector {}

impl MetaMaskConnector {
    /// MetaMask connector info.
    pub const INFO: ConnectorInfo = ConnectorInfo {
        id: "metamask",
        name: "MetaMask",
        rdns: Some("io.metamask"),
        icon_url: "data:image/svg+xml;base64,PHN2ZyB3aWR0aD0iMzIiIGhlaWdodD0iMzIiIHZpZXdCb3g9IjAgMCAzMiAzMiIgZmlsbD0ibm9uZSIgeG1sbnM9Imh0dHA6Ly93d3cudzMub3JnLzIwMDAvc3ZnIj4KPHJlY3Qgd2lkdGg9IjMyIiBoZWlnaHQ9IjMyIiBmaWxsPSIjRjY4NTFBIi8+Cjwvc3ZnPgo=",
        icon_background: "#fff",
        icon_accent: Some("#f6851a"),
        download_urls: Some(DownloadUrls {
            chrome: Some("https://chrome.google.com/webstore/detail/metamask/nkbihfbeogaeaoehlefnkodbefgpgknn"),
            firefox: Some("https://addons.mozilla.org/en-US/firefox/addon/ether-metamask/"),
            browser_extension: Some("https://metamask.io/download/"),
            android: None,
            ios: None,
            mobile: None,
            edge: None,
            safari: None,
            desktop: None,
        }),
    };

    /// Create a new MetaMask connector.
    ///
    /// Attempts to find the MetaMask provider in `window.ethereum`.
    /// If MetaMask is not installed, an empty JsValue is stored and
    /// `is_installed()` will return false.
    pub fn new() -> Self {
        let provider = get_injected_provider(Some(ProviderFlag::IsMetaMask), None)
            .filter(|p| is_metamask(p))
            .unwrap_or(JsValue::UNDEFINED);

        Self {
            provider,
            listeners: ListenerStorage::default(),
        }
    }
}

impl Default for MetaMaskConnector {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for MetaMaskConnector {
    fn drop(&mut self) {
        self.remove_all_listeners();
    }
}

impl ConnectorMetadata for MetaMaskConnector {
    fn metadata(&self) -> &ConnectorInfo {
        &Self::INFO
    }

    fn is_installed(&self) -> bool {
        !self.provider.is_undefined() && !self.provider.is_null()
    }

    fn preferred_method(&self) -> ConnectionMethod {
        if self.is_installed() {
            ConnectionMethod::Injected
        } else {
            ConnectionMethod::WalletConnect
        }
    }

    fn mobile_uri(&self, wc_uri: &str) -> Option<String> {
        Some(format!(
            "https://metamask.app.link/wc?uri={}",
            urlencoding::encode(wc_uri)
        ))
    }

    fn qr_code_uri(&self, wc_uri: &str) -> Option<String> {
        Some(format!(
            "https://metamask.app.link/wc?uri={}",
            urlencoding::encode(wc_uri)
        ))
    }
}

impl InjectedProvider for MetaMaskConnector {
    fn js_provider(&self) -> &JsValue {
        &self.provider
    }

    fn listeners(&self) -> &ListenerStorage {
        &self.listeners
    }
}
