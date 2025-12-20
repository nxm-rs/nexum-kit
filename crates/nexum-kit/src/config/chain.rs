//! Chain configuration types
//!
//! Extends `alloy_chains` with UI metadata (icons, colors, RPC URLs) while
//! reusing its chain definitions and metadata.

use alloy_chains::{Chain, NamedChain};
use serde::{Deserialize, Serialize};

/// Native currency configuration for a chain
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Currency {
    /// Currency name (e.g., "Ether")
    pub name: &'static str,
    /// Currency symbol (e.g., "ETH")
    pub symbol: &'static str,
    /// Number of decimals (typically 18)
    pub decimals: u8,
}

impl Currency {
    /// Create currency from alloy_chains symbol, with common defaults
    pub fn from_symbol(symbol: &'static str) -> Self {
        Self {
            name: symbol,
            symbol,
            decimals: 18,
        }
    }

    /// Ethereum's native currency
    pub const fn eth() -> Self {
        Self {
            name: "Ether",
            symbol: "ETH",
            decimals: 18,
        }
    }
}

/// Configuration for a blockchain network
///
/// Wraps `alloy_chains::Chain` and extends it with UI metadata and RPC configuration.
/// Uses chain data from alloy_chains where available (explorer URLs, currency symbols).
#[derive(Debug, Clone)]
pub struct ChainConfig {
    /// The underlying alloy Chain
    pub chain: Chain,
    /// RPC URL for blockchain communication (required)
    pub rpc_url: String,
    /// Chain icon URL (optional, for UI display)
    pub icon_url: Option<&'static str>,
    /// Brand/accent color for the chain (hex, for UI display)
    pub color: &'static str,
}

impl ChainConfig {
    /// Create a new chain config from an alloy Chain
    pub fn new(chain: impl Into<Chain>, rpc_url: impl Into<String>) -> Self {
        let chain = chain.into();
        let (icon_url, color) = get_chain_ui_metadata(&chain);
        Self {
            chain,
            rpc_url: rpc_url.into(),
            icon_url,
            color,
        }
    }

    /// Create a chain config builder for more control
    pub fn builder(chain: impl Into<Chain>) -> ChainConfigBuilder {
        ChainConfigBuilder::new(chain)
    }

    /// Get the chain ID
    pub fn id(&self) -> u64 {
        self.chain.id()
    }

    /// Get the chain name (from alloy_chains or formatted ID)
    pub fn name(&self) -> String {
        match self.chain.named() {
            Some(named) => format!("{}", named),
            None => format!("Chain {}", self.chain.id()),
        }
    }

    /// Get native currency symbol (from alloy_chains)
    pub fn native_currency_symbol(&self) -> &'static str {
        self.chain
            .named()
            .and_then(|n| n.native_currency_symbol())
            .unwrap_or("ETH")
    }

    /// Get block explorer URL (from alloy_chains)
    pub fn block_explorer(&self) -> Option<&'static str> {
        self.chain
            .named()
            .and_then(|n| n.etherscan_urls())
            .map(|(_, base)| base)
    }

    /// Whether this is a testnet
    pub fn is_testnet(&self) -> bool {
        self.chain
            .named()
            .map(|n| n.is_testnet())
            .unwrap_or(false)
    }

    /// Convert to EIP-3085 `wallet_addEthereumChain` parameters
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

        if let Some(icon) = self.icon_url {
            params["iconUrls"] = serde_json::json!([icon]);
        }

        params
    }
}

/// Builder for creating chain configurations with custom settings
pub struct ChainConfigBuilder {
    chain: Chain,
    rpc_url: Option<String>,
    icon_url: Option<&'static str>,
    color: Option<&'static str>,
}

impl ChainConfigBuilder {
    /// Create a new builder for the given chain
    pub fn new(chain: impl Into<Chain>) -> Self {
        Self {
            chain: chain.into(),
            rpc_url: None,
            icon_url: None,
            color: None,
        }
    }

    /// Set the RPC URL (required)
    pub fn rpc_url(mut self, rpc_url: impl Into<String>) -> Self {
        self.rpc_url = Some(rpc_url.into());
        self
    }

    /// Override the icon URL
    pub fn icon_url(mut self, url: &'static str) -> Self {
        self.icon_url = Some(url);
        self
    }

    /// Override the brand color
    pub fn color(mut self, color: &'static str) -> Self {
        self.color = Some(color);
        self
    }

    /// Build the chain configuration
    ///
    /// # Panics
    /// Panics if RPC URL is not set
    pub fn build(self) -> ChainConfig {
        let (default_icon, default_color) = get_chain_ui_metadata(&self.chain);
        ChainConfig {
            chain: self.chain,
            rpc_url: self.rpc_url.expect("RPC URL is required"),
            icon_url: self.icon_url.or(default_icon),
            color: self.color.unwrap_or(default_color),
        }
    }
}

// ============================================================================
// UI Metadata (icons and colors not available in alloy_chains)
// ============================================================================

// Icon URLs use the llamao.fi CDN which hosts chain icons
const ETHEREUM_ICON: &str = "https://icons.llamao.fi/icons/chains/rsz_ethereum.jpg";
const POLYGON_ICON: &str = "https://icons.llamao.fi/icons/chains/rsz_polygon.jpg";
const ARBITRUM_ICON: &str = "https://icons.llamao.fi/icons/chains/rsz_arbitrum.jpg";
const OPTIMISM_ICON: &str = "https://icons.llamao.fi/icons/chains/rsz_optimism.jpg";
const BASE_ICON: &str = "https://icons.llamao.fi/icons/chains/rsz_base.jpg";
const GNOSIS_ICON: &str = "https://icons.llamao.fi/icons/chains/rsz_xdai.jpg";
const AVALANCHE_ICON: &str = "https://icons.llamao.fi/icons/chains/rsz_avalanche.jpg";
const BSC_ICON: &str = "https://icons.llamao.fi/icons/chains/rsz_binance.jpg";
const ZKSYNC_ICON: &str = "https://icons.llamao.fi/icons/chains/rsz_zksync.jpg";
const LINEA_ICON: &str = "https://icons.llamao.fi/icons/chains/rsz_linea.jpg";
const SCROLL_ICON: &str = "https://icons.llamao.fi/icons/chains/rsz_scroll.jpg";
const BLAST_ICON: &str = "https://icons.llamao.fi/icons/chains/rsz_blast.jpg";
const FANTOM_ICON: &str = "https://icons.llamao.fi/icons/chains/rsz_fantom.jpg";
const MOONBEAM_ICON: &str = "https://icons.llamao.fi/icons/chains/rsz_moonbeam.jpg";
const CRONOS_ICON: &str = "https://icons.llamao.fi/icons/chains/rsz_cronos.jpg";
const CELO_ICON: &str = "https://icons.llamao.fi/icons/chains/rsz_celo.jpg";
const MANTLE_ICON: &str = "https://icons.llamao.fi/icons/chains/rsz_mantle.jpg";

/// Get UI metadata (icon, color) for a chain
/// Returns (Option<icon_url>, color)
fn get_chain_ui_metadata(chain: &Chain) -> (Option<&'static str>, &'static str) {
    match chain.named() {
        Some(named) => match named {
            // Ethereum & testnets
            NamedChain::Mainnet => (Some(ETHEREUM_ICON), "#627EEA"),
            NamedChain::Sepolia => (Some(ETHEREUM_ICON), "#CFB5F0"),
            NamedChain::Holesky => (Some(ETHEREUM_ICON), "#9B8FF6"),
            NamedChain::Goerli => (Some(ETHEREUM_ICON), "#F6C343"),

            // Polygon
            NamedChain::Polygon => (Some(POLYGON_ICON), "#8247E5"),
            NamedChain::PolygonAmoy => (Some(POLYGON_ICON), "#8247E5"),

            // Arbitrum
            NamedChain::Arbitrum => (Some(ARBITRUM_ICON), "#28A0F0"),
            NamedChain::ArbitrumSepolia => (Some(ARBITRUM_ICON), "#28A0F0"),
            NamedChain::ArbitrumNova => (Some(ARBITRUM_ICON), "#E57310"),

            // Optimism
            NamedChain::Optimism => (Some(OPTIMISM_ICON), "#FF0420"),
            NamedChain::OptimismSepolia => (Some(OPTIMISM_ICON), "#FF0420"),

            // Base
            NamedChain::Base => (Some(BASE_ICON), "#0052FF"),
            NamedChain::BaseSepolia => (Some(BASE_ICON), "#0052FF"),

            // Gnosis
            NamedChain::Gnosis => (Some(GNOSIS_ICON), "#04795B"),
            NamedChain::Chiado => (Some(GNOSIS_ICON), "#04795B"),

            // Avalanche
            NamedChain::Avalanche => (Some(AVALANCHE_ICON), "#E84142"),
            NamedChain::AvalancheFuji => (Some(AVALANCHE_ICON), "#E84142"),

            // BSC
            NamedChain::BinanceSmartChain => (Some(BSC_ICON), "#F0B90B"),
            NamedChain::BinanceSmartChainTestnet => (Some(BSC_ICON), "#F0B90B"),

            // zkSync
            NamedChain::ZkSync => (Some(ZKSYNC_ICON), "#8C8DFC"),

            // Linea
            NamedChain::Linea => (Some(LINEA_ICON), "#121212"),

            // Scroll
            NamedChain::Scroll => (Some(SCROLL_ICON), "#FFEEDA"),

            // Blast
            NamedChain::Blast => (Some(BLAST_ICON), "#FCFC03"),

            // Fantom
            NamedChain::Fantom => (Some(FANTOM_ICON), "#1969FF"),

            // Moonbeam
            NamedChain::Moonbeam => (Some(MOONBEAM_ICON), "#53CBC9"),
            NamedChain::Moonriver => (Some(MOONBEAM_ICON), "#F2B705"),

            // Cronos
            NamedChain::Cronos => (Some(CRONOS_ICON), "#002D74"),

            // Celo
            NamedChain::Celo => (Some(CELO_ICON), "#35D07F"),

            // Mantle
            NamedChain::Mantle => (Some(MANTLE_ICON), "#000000"),

            // Default for other named chains
            _ => (None, "#808080"),
        },
        // Unknown chain ID
        None => (None, "#808080"),
    }
}

// ============================================================================
// Pre-defined chain configurations with default public RPC URLs
// ============================================================================

/// Ethereum Mainnet with public RPC
pub fn mainnet() -> ChainConfig {
    ChainConfig::new(NamedChain::Mainnet, "https://eth.llamarpc.com")
}

/// Sepolia Testnet with public RPC
pub fn sepolia() -> ChainConfig {
    ChainConfig::new(NamedChain::Sepolia, "https://rpc.sepolia.org")
}

/// Holesky Testnet with public RPC
pub fn holesky() -> ChainConfig {
    ChainConfig::new(NamedChain::Holesky, "https://ethereum-holesky-rpc.publicnode.com")
}

/// Polygon Mainnet with public RPC
pub fn polygon() -> ChainConfig {
    ChainConfig::new(NamedChain::Polygon, "https://polygon-rpc.com")
}

/// Polygon Amoy Testnet with public RPC
pub fn polygon_amoy() -> ChainConfig {
    ChainConfig::new(NamedChain::PolygonAmoy, "https://rpc-amoy.polygon.technology")
}

/// Arbitrum One with public RPC
pub fn arbitrum() -> ChainConfig {
    ChainConfig::new(NamedChain::Arbitrum, "https://arb1.arbitrum.io/rpc")
}

/// Arbitrum Sepolia Testnet with public RPC
pub fn arbitrum_sepolia() -> ChainConfig {
    ChainConfig::new(NamedChain::ArbitrumSepolia, "https://sepolia-rollup.arbitrum.io/rpc")
}

/// Arbitrum Nova with public RPC
pub fn arbitrum_nova() -> ChainConfig {
    ChainConfig::new(NamedChain::ArbitrumNova, "https://nova.arbitrum.io/rpc")
}

/// OP Mainnet (Optimism) with public RPC
pub fn optimism() -> ChainConfig {
    ChainConfig::new(NamedChain::Optimism, "https://mainnet.optimism.io")
}

/// OP Sepolia Testnet with public RPC
pub fn optimism_sepolia() -> ChainConfig {
    ChainConfig::new(NamedChain::OptimismSepolia, "https://sepolia.optimism.io")
}

/// Base Mainnet with public RPC
pub fn base() -> ChainConfig {
    ChainConfig::new(NamedChain::Base, "https://mainnet.base.org")
}

/// Base Sepolia Testnet with public RPC
pub fn base_sepolia() -> ChainConfig {
    ChainConfig::new(NamedChain::BaseSepolia, "https://sepolia.base.org")
}

/// Gnosis Chain with public RPC
pub fn gnosis() -> ChainConfig {
    ChainConfig::new(NamedChain::Gnosis, "https://rpc.gnosischain.com")
}

/// Gnosis Chiado Testnet with public RPC
pub fn gnosis_chiado() -> ChainConfig {
    ChainConfig::new(NamedChain::Chiado, "https://rpc.chiadochain.net")
}

/// Avalanche C-Chain with public RPC
pub fn avalanche() -> ChainConfig {
    ChainConfig::new(NamedChain::Avalanche, "https://api.avax.network/ext/bc/C/rpc")
}

/// Avalanche Fuji Testnet with public RPC
pub fn avalanche_fuji() -> ChainConfig {
    ChainConfig::new(NamedChain::AvalancheFuji, "https://api.avax-test.network/ext/bc/C/rpc")
}

/// BNB Smart Chain with public RPC
pub fn bsc() -> ChainConfig {
    ChainConfig::new(NamedChain::BinanceSmartChain, "https://bsc-dataseed.binance.org")
}

/// BNB Smart Chain Testnet with public RPC
pub fn bsc_testnet() -> ChainConfig {
    ChainConfig::new(NamedChain::BinanceSmartChainTestnet, "https://data-seed-prebsc-1-s1.binance.org:8545")
}

/// zkSync Era with public RPC
pub fn zksync() -> ChainConfig {
    ChainConfig::new(NamedChain::ZkSync, "https://mainnet.era.zksync.io")
}

/// Linea Mainnet with public RPC
pub fn linea() -> ChainConfig {
    ChainConfig::new(NamedChain::Linea, "https://rpc.linea.build")
}

/// Scroll Mainnet with public RPC
pub fn scroll() -> ChainConfig {
    ChainConfig::new(NamedChain::Scroll, "https://rpc.scroll.io")
}

/// Blast Mainnet with public RPC
pub fn blast() -> ChainConfig {
    ChainConfig::new(NamedChain::Blast, "https://rpc.blast.io")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mainnet_uses_alloy_chains() {
        let chain = mainnet();
        assert_eq!(chain.id(), 1);
        assert_eq!(chain.native_currency_symbol(), "ETH");
        assert!(chain.block_explorer().is_some());
        assert!(!chain.is_testnet());
    }

    #[test]
    fn test_sepolia_is_testnet() {
        let chain = sepolia();
        assert!(chain.is_testnet());
    }

    #[test]
    fn test_custom_chain_with_builder() {
        let chain = ChainConfig::builder(12345u64)
            .rpc_url("https://rpc.mychain.com")
            .color("#FF0000")
            .build();

        assert_eq!(chain.id(), 12345);
        assert_eq!(chain.color, "#FF0000");
    }

    #[test]
    fn test_override_rpc_url() {
        let chain = ChainConfig::builder(NamedChain::Mainnet)
            .rpc_url("https://my-custom-rpc.com")
            .build();

        assert_eq!(chain.id(), 1);
        assert_eq!(chain.rpc_url, "https://my-custom-rpc.com");
        // Still gets the default icon and color
        assert!(chain.icon_url.is_some());
    }

    #[test]
    fn test_add_chain_params() {
        let chain = mainnet();
        let params = chain.to_add_chain_params();

        assert_eq!(params["chainId"], "0x1");
        assert!(params["blockExplorerUrls"].is_array());
    }
}
