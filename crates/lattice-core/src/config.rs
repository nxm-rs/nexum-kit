//! Framework-agnostic configuration.

use alloy_chains::Chain;
use std::collections::HashMap;

/// Configuration for a chain.
#[derive(Clone, Debug)]
pub struct ChainConfig {
    /// Chain definition.
    pub chain: Chain,
    /// RPC URL.
    pub rpc_url: String,
    /// Block explorer URL.
    pub block_explorer: Option<String>,
    /// Icon URL.
    pub icon_url: Option<String>,
}

impl ChainConfig {
    pub fn new(chain: Chain, rpc_url: impl Into<String>) -> Self {
        Self {
            chain,
            rpc_url: rpc_url.into(),
            block_explorer: None,
            icon_url: None,
        }
    }

    pub fn with_block_explorer(mut self, url: impl Into<String>) -> Self {
        self.block_explorer = Some(url.into());
        self
    }

    pub fn with_icon(mut self, url: impl Into<String>) -> Self {
        self.icon_url = Some(url.into());
        self
    }

    pub fn id(&self) -> u64 {
        self.chain.id()
    }

    pub fn name(&self) -> &str {
        self.chain.named().map(|n| n.as_str()).unwrap_or("Unknown")
    }

    pub fn block_explorer(&self) -> Option<&str> {
        self.block_explorer.as_deref()
    }

    /// Get native currency symbol for the chain.
    pub fn native_currency_symbol(&self) -> &str {
        match self.chain.named() {
            Some(chain) => match chain {
                alloy_chains::NamedChain::Mainnet
                | alloy_chains::NamedChain::Sepolia
                | alloy_chains::NamedChain::Goerli
                | alloy_chains::NamedChain::Holesky
                | alloy_chains::NamedChain::Arbitrum
                | alloy_chains::NamedChain::ArbitrumSepolia
                | alloy_chains::NamedChain::Optimism
                | alloy_chains::NamedChain::OptimismSepolia
                | alloy_chains::NamedChain::Base
                | alloy_chains::NamedChain::BaseSepolia
                | alloy_chains::NamedChain::Linea
                | alloy_chains::NamedChain::Scroll
                | alloy_chains::NamedChain::Zora
                | alloy_chains::NamedChain::Blast => "ETH",
                alloy_chains::NamedChain::Polygon | alloy_chains::NamedChain::PolygonAmoy => "MATIC",
                alloy_chains::NamedChain::Gnosis | alloy_chains::NamedChain::Chiado => "xDAI",
                alloy_chains::NamedChain::Avalanche | alloy_chains::NamedChain::AvalancheFuji => "AVAX",
                alloy_chains::NamedChain::BinanceSmartChain | alloy_chains::NamedChain::BinanceSmartChainTestnet => "BNB",
                _ => "ETH",
            },
            None => "ETH",
        }
    }

    /// Convert to EIP-3085 `wallet_addEthereumChain` parameters.
    pub fn to_add_chain_params(&self) -> serde_json::Value {
        let mut params = serde_json::json!({
            "chainId": format!("0x{:x}", self.id()),
            "chainName": self.name(),
            "nativeCurrency": {
                "name": self.native_currency_symbol(),
                "symbol": self.native_currency_symbol(),
                "decimals": 18,
            },
            "rpcUrls": [&self.rpc_url],
        });

        if let Some(explorer) = self.block_explorer() {
            params["blockExplorerUrls"] = serde_json::json!([explorer]);
        }

        if let Some(ref icon) = self.icon_url {
            params["iconUrls"] = serde_json::json!([icon]);
        }

        params
    }
}

// Pre-defined chain configs
impl ChainConfig {
    pub fn mainnet() -> Self {
        Self::new(Chain::mainnet(), "https://eth.llamarpc.com")
            .with_block_explorer("https://etherscan.io")
    }

    pub fn sepolia() -> Self {
        Self::new(Chain::sepolia(), "https://sepolia.drpc.org")
            .with_block_explorer("https://sepolia.etherscan.io")
    }

    pub fn arbitrum() -> Self {
        Self::new(Chain::from_id(42161), "https://arb1.arbitrum.io/rpc")
            .with_block_explorer("https://arbiscan.io")
    }

    pub fn optimism() -> Self {
        Self::new(Chain::from_id(10), "https://mainnet.optimism.io")
            .with_block_explorer("https://optimistic.etherscan.io")
    }

    pub fn base() -> Self {
        Self::new(Chain::from_id(8453), "https://mainnet.base.org")
            .with_block_explorer("https://basescan.org")
    }

    pub fn polygon() -> Self {
        Self::new(Chain::from_id(137), "https://polygon-rpc.com")
            .with_block_explorer("https://polygonscan.com")
    }

    pub fn gnosis() -> Self {
        Self::new(Chain::from_id(100), "https://rpc.gnosischain.com")
            .with_block_explorer("https://gnosisscan.io")
    }
}

/// Configuration for lattice.
#[derive(Clone, Debug)]
pub struct LatticeConfig {
    /// Supported chains.
    pub chains: Vec<ChainConfig>,
    /// RPC URL lookup by chain ID.
    rpc_urls: HashMap<u64, String>,
    /// Auto-reconnect on page load.
    pub auto_reconnect: bool,
    /// Storage key prefix.
    pub storage_prefix: String,
}

impl LatticeConfig {
    pub fn builder() -> LatticeConfigBuilder {
        LatticeConfigBuilder::default()
    }

    pub fn rpc_url(&self, chain_id: u64) -> Option<&str> {
        self.rpc_urls.get(&chain_id).map(|s| s.as_str())
    }

    pub fn rpc_url_for_chain(&self, chain: Chain) -> Option<&str> {
        self.rpc_url(chain.id())
    }

    pub fn chain_ids(&self) -> Vec<u64> {
        self.chains.iter().map(|c| c.id()).collect()
    }

    pub fn default_chain(&self) -> Option<&ChainConfig> {
        self.chains.first()
    }

    pub fn chain(&self, chain_id: u64) -> Option<&ChainConfig> {
        self.chains.iter().find(|c| c.id() == chain_id)
    }
}

/// Builder for LatticeConfig.
#[derive(Default)]
pub struct LatticeConfigBuilder {
    chains: Vec<ChainConfig>,
    auto_reconnect: bool,
    storage_prefix: String,
}

impl LatticeConfigBuilder {
    pub fn chains(mut self, chains: Vec<ChainConfig>) -> Self {
        self.chains = chains;
        self
    }

    pub fn chain(mut self, chain: ChainConfig) -> Self {
        self.chains.push(chain);
        self
    }

    pub fn auto_reconnect(mut self, enabled: bool) -> Self {
        self.auto_reconnect = enabled;
        self
    }

    pub fn storage_prefix(mut self, prefix: impl Into<String>) -> Self {
        self.storage_prefix = prefix.into();
        self
    }

    pub fn build(self) -> LatticeConfig {
        let rpc_urls: HashMap<u64, String> = self
            .chains
            .iter()
            .map(|c| (c.id(), c.rpc_url.clone()))
            .collect();

        LatticeConfig {
            chains: self.chains,
            rpc_urls,
            auto_reconnect: self.auto_reconnect,
            storage_prefix: if self.storage_prefix.is_empty() {
                "lattice".to_string()
            } else {
                self.storage_prefix
            },
        }
    }
}
