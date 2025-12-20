//! NexumKitConfig builder and related types
//!
//! Provides the main configuration struct for NexumKit with a builder pattern.

use std::sync::Arc;
use crate::account::AccountConnector;
use super::chain::ChainConfig;
use super::storage::{Storage, LocalStorage};

/// App metadata for wallet connections (WalletConnect, etc.)
#[derive(Debug, Clone)]
pub struct AppInfo {
    /// Application name
    pub name: String,
    /// Application description (optional)
    pub description: Option<String>,
    /// Application URL (optional)
    pub url: Option<String>,
    /// Application icon URL (optional)
    pub icon: Option<String>,
}

impl AppInfo {
    /// Create new app info with just a name
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            description: None,
            url: None,
            icon: None,
        }
    }

    /// Set the description
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Set the URL
    pub fn url(mut self, url: impl Into<String>) -> Self {
        self.url = Some(url.into());
        self
    }

    /// Set the icon URL
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }
}

impl Default for AppInfo {
    fn default() -> Self {
        Self::new("NexumKit App")
    }
}

/// A group of connectors for display in the UI
///
/// Similar to RainbowKit's wallet groups (Popular, Other, etc.)
#[derive(Clone)]
pub struct ConnectorGroup {
    /// Group name (e.g., "Popular", "More")
    pub name: String,
    /// Connectors in this group
    pub connectors: Vec<Arc<dyn AccountConnector>>,
}

impl ConnectorGroup {
    /// Create a new connector group
    pub fn new(name: impl Into<String>, connectors: Vec<Arc<dyn AccountConnector>>) -> Self {
        Self {
            name: name.into(),
            connectors,
        }
    }

    /// Create a "Popular" group
    pub fn popular(connectors: Vec<Arc<dyn AccountConnector>>) -> Self {
        Self::new("Popular", connectors)
    }

    /// Create a "More" group for additional wallets
    pub fn more(connectors: Vec<Arc<dyn AccountConnector>>) -> Self {
        Self::new("More", connectors)
    }
}

impl std::fmt::Debug for ConnectorGroup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConnectorGroup")
            .field("name", &self.name)
            .field("connectors", &format!("[{} connectors]", self.connectors.len()))
            .finish()
    }
}

/// Main configuration for NexumKit
///
/// Created via the builder pattern. Contains all settings needed to initialize
/// the NexumKitProvider.
#[derive(Clone)]
pub struct NexumKitConfig {
    /// Chain configurations with RPC URLs
    pub chains: Vec<ChainConfig>,

    /// Connector groups to display
    pub connectors: Vec<ConnectorGroup>,

    /// App metadata for WalletConnect and other protocols
    pub app_info: AppInfo,

    /// Initial chain ID (defaults to first chain)
    pub initial_chain_id: Option<u64>,

    /// Auto-reconnect to last connector on page load
    pub auto_reconnect: bool,

    /// Storage implementation for persistence
    pub storage: Arc<dyn Storage + Send + Sync>,
}

impl std::fmt::Debug for NexumKitConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NexumKitConfig")
            .field("chains", &self.chains.iter().map(|c| c.id()).collect::<Vec<_>>())
            .field("connectors", &self.connectors)
            .field("app_info", &self.app_info)
            .field("initial_chain_id", &self.initial_chain_id)
            .field("auto_reconnect", &self.auto_reconnect)
            .finish()
    }
}

impl NexumKitConfig {
    /// Create a new config builder
    pub fn builder() -> NexumKitConfigBuilder {
        NexumKitConfigBuilder::new()
    }

    /// Get chain config by ID
    pub fn chain(&self, chain_id: u64) -> Option<&ChainConfig> {
        self.chains.iter().find(|c| c.id() == chain_id)
    }

    /// Get the RPC URL for a chain
    pub fn rpc_url(&self, chain_id: u64) -> Option<&str> {
        self.chain(chain_id).map(|c| c.rpc_url.as_str())
    }

    /// Get the initial chain (first chain or specified initial)
    pub fn initial_chain(&self) -> Option<&ChainConfig> {
        if let Some(id) = self.initial_chain_id {
            self.chain(id)
        } else {
            self.chains.first()
        }
    }

    /// Get all connectors flattened from groups
    pub fn all_connectors(&self) -> impl Iterator<Item = &Arc<dyn AccountConnector>> {
        self.connectors.iter().flat_map(|g| g.connectors.iter())
    }

    /// Find a connector by ID
    pub fn find_connector(&self, id: &str) -> Option<Arc<dyn AccountConnector>> {
        self.all_connectors()
            .find(|c| c.metadata().id == id)
            .cloned()
    }
}

/// Builder for NexumKitConfig
pub struct NexumKitConfigBuilder {
    chains: Vec<ChainConfig>,
    connectors: Vec<ConnectorGroup>,
    app_name: Option<String>,
    app_description: Option<String>,
    app_url: Option<String>,
    app_icon: Option<String>,
    initial_chain_id: Option<u64>,
    auto_reconnect: bool,
    storage: Option<Arc<dyn Storage + Send + Sync>>,
}

impl NexumKitConfigBuilder {
    /// Create a new builder with defaults
    pub fn new() -> Self {
        Self {
            chains: Vec::new(),
            connectors: Vec::new(),
            app_name: None,
            app_description: None,
            app_url: None,
            app_icon: None,
            initial_chain_id: None,
            auto_reconnect: true,
            storage: None,
        }
    }

    /// Set the app name (required)
    pub fn app_name(mut self, name: impl Into<String>) -> Self {
        self.app_name = Some(name.into());
        self
    }

    /// Set the app description
    pub fn app_description(mut self, description: impl Into<String>) -> Self {
        self.app_description = Some(description.into());
        self
    }

    /// Set the app URL
    pub fn app_url(mut self, url: impl Into<String>) -> Self {
        self.app_url = Some(url.into());
        self
    }

    /// Set the app icon URL
    pub fn app_icon(mut self, icon: impl Into<String>) -> Self {
        self.app_icon = Some(icon.into());
        self
    }

    /// Set the chain configurations
    pub fn chains(mut self, chains: Vec<ChainConfig>) -> Self {
        self.chains = chains;
        self
    }

    /// Add a single chain configuration
    pub fn chain(mut self, chain: ChainConfig) -> Self {
        self.chains.push(chain);
        self
    }

    /// Set the connector groups
    pub fn connectors(mut self, connectors: Vec<ConnectorGroup>) -> Self {
        self.connectors = connectors;
        self
    }

    /// Add a connector group
    pub fn connector_group(mut self, group: ConnectorGroup) -> Self {
        self.connectors.push(group);
        self
    }

    /// Set the initial chain ID
    pub fn initial_chain_id(mut self, chain_id: u64) -> Self {
        self.initial_chain_id = Some(chain_id);
        self
    }

    /// Enable or disable auto-reconnect (default: true)
    pub fn auto_reconnect(mut self, enabled: bool) -> Self {
        self.auto_reconnect = enabled;
        self
    }

    /// Set custom storage implementation
    pub fn storage(mut self, storage: Arc<dyn Storage + Send + Sync>) -> Self {
        self.storage = Some(storage);
        self
    }

    /// Build the configuration
    ///
    /// # Panics
    /// Panics if app_name is not set or if no chains are configured
    pub fn build(self) -> NexumKitConfig {
        let app_name = self.app_name.expect("app_name is required");

        assert!(!self.chains.is_empty(), "At least one chain must be configured");

        let app_info = AppInfo {
            name: app_name,
            description: self.app_description,
            url: self.app_url,
            icon: self.app_icon,
        };

        let storage = self.storage.unwrap_or_else(|| {
            Arc::new(LocalStorage::default())
        });

        NexumKitConfig {
            chains: self.chains,
            connectors: self.connectors,
            app_info,
            initial_chain_id: self.initial_chain_id,
            auto_reconnect: self.auto_reconnect,
            storage,
        }
    }
}

impl Default for NexumKitConfigBuilder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::chains::mainnet;

    #[test]
    fn test_builder_basic() {
        let config = NexumKitConfig::builder()
            .app_name("Test App")
            .chains(vec![mainnet()])
            .build();

        assert_eq!(config.app_info.name, "Test App");
        assert_eq!(config.chains.len(), 1);
        assert!(config.auto_reconnect);
    }

    #[test]
    fn test_builder_full() {
        let config = NexumKitConfig::builder()
            .app_name("My dApp")
            .app_description("A decentralized application")
            .app_url("https://mydapp.com")
            .chains(vec![mainnet()])
            .auto_reconnect(false)
            .initial_chain_id(1)
            .build();

        assert_eq!(config.app_info.name, "My dApp");
        assert_eq!(config.app_info.description, Some("A decentralized application".to_string()));
        assert!(!config.auto_reconnect);
        assert_eq!(config.initial_chain_id, Some(1));
    }

    #[test]
    #[should_panic(expected = "app_name is required")]
    fn test_builder_requires_app_name() {
        NexumKitConfig::builder()
            .chains(vec![mainnet()])
            .build();
    }

    #[test]
    #[should_panic(expected = "At least one chain must be configured")]
    fn test_builder_requires_chains() {
        NexumKitConfig::builder()
            .app_name("Test")
            .build();
    }

    #[test]
    fn test_chain_lookup() {
        let config = NexumKitConfig::builder()
            .app_name("Test")
            .chains(vec![mainnet()])
            .build();

        assert!(config.chain(1).is_some());
        assert!(config.chain(999).is_none());
        assert!(config.rpc_url(1).is_some());
    }
}
