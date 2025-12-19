/// Chain metadata with pretty names and icon URLs
/// Based on https://github.com/ethereum-lists/chains
#[derive(Clone, Debug)]
pub struct ChainInfo {
    pub name: &'static str,
    pub symbol: &'static str,
    pub icon_url: Option<&'static str>,
    pub color: &'static str,
}

/// Get chain info for a chain ID with pretty display names
/// Icon URLs use the llamao.fi CDN which hosts chain icons
pub fn get_chain_info(chain_id: u64) -> ChainInfo {
    match chain_id {
        // Ethereum
        1 => ChainInfo {
            name: "Ethereum",
            symbol: "ETH",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_ethereum.jpg"),
            color: "#627EEA",
        },
        // Sepolia
        11155111 => ChainInfo {
            name: "Sepolia",
            symbol: "ETH",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_ethereum.jpg"),
            color: "#CFB5F0",
        },
        // Goerli
        5 => ChainInfo {
            name: "Goerli",
            symbol: "ETH",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_ethereum.jpg"),
            color: "#F6C343",
        },
        // Holesky
        17000 => ChainInfo {
            name: "Holesky",
            symbol: "ETH",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_ethereum.jpg"),
            color: "#9B8FF6",
        },
        // Polygon
        137 => ChainInfo {
            name: "Polygon",
            symbol: "MATIC",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_polygon.jpg"),
            color: "#8247E5",
        },
        // Polygon Amoy (testnet)
        80002 => ChainInfo {
            name: "Polygon Amoy",
            symbol: "MATIC",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_polygon.jpg"),
            color: "#8247E5",
        },
        // Arbitrum One
        42161 => ChainInfo {
            name: "Arbitrum One",
            symbol: "ETH",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_arbitrum.jpg"),
            color: "#28A0F0",
        },
        // Arbitrum Sepolia
        421614 => ChainInfo {
            name: "Arbitrum Sepolia",
            symbol: "ETH",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_arbitrum.jpg"),
            color: "#28A0F0",
        },
        // Arbitrum Nova
        42170 => ChainInfo {
            name: "Arbitrum Nova",
            symbol: "ETH",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_arbitrum.jpg"),
            color: "#E57310",
        },
        // Optimism
        10 => ChainInfo {
            name: "OP Mainnet",
            symbol: "ETH",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_optimism.jpg"),
            color: "#FF0420",
        },
        // Optimism Sepolia
        11155420 => ChainInfo {
            name: "OP Sepolia",
            symbol: "ETH",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_optimism.jpg"),
            color: "#FF0420",
        },
        // Base
        8453 => ChainInfo {
            name: "Base",
            symbol: "ETH",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_base.jpg"),
            color: "#0052FF",
        },
        // Base Sepolia
        84532 => ChainInfo {
            name: "Base Sepolia",
            symbol: "ETH",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_base.jpg"),
            color: "#0052FF",
        },
        // Gnosis (formerly xDai)
        100 => ChainInfo {
            name: "Gnosis",
            symbol: "xDAI",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_xdai.jpg"),
            color: "#04795B",
        },
        // Gnosis Chiado (testnet)
        10200 => ChainInfo {
            name: "Gnosis Chiado",
            symbol: "xDAI",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_xdai.jpg"),
            color: "#04795B",
        },
        // Avalanche C-Chain
        43114 => ChainInfo {
            name: "Avalanche",
            symbol: "AVAX",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_avalanche.jpg"),
            color: "#E84142",
        },
        // Avalanche Fuji (testnet)
        43113 => ChainInfo {
            name: "Avalanche Fuji",
            symbol: "AVAX",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_avalanche.jpg"),
            color: "#E84142",
        },
        // BNB Smart Chain
        56 => ChainInfo {
            name: "BNB Smart Chain",
            symbol: "BNB",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_binance.jpg"),
            color: "#F0B90B",
        },
        // BNB Testnet
        97 => ChainInfo {
            name: "BNB Testnet",
            symbol: "tBNB",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_binance.jpg"),
            color: "#F0B90B",
        },
        // Fantom
        250 => ChainInfo {
            name: "Fantom",
            symbol: "FTM",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_fantom.jpg"),
            color: "#1969FF",
        },
        // zkSync Era
        324 => ChainInfo {
            name: "zkSync Era",
            symbol: "ETH",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_zksync.jpg"),
            color: "#8C8DFC",
        },
        // Linea
        59144 => ChainInfo {
            name: "Linea",
            symbol: "ETH",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_linea.jpg"),
            color: "#121212",
        },
        // Scroll
        534352 => ChainInfo {
            name: "Scroll",
            symbol: "ETH",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_scroll.jpg"),
            color: "#FFEEDA",
        },
        // Zora
        7777777 => ChainInfo {
            name: "Zora",
            symbol: "ETH",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_zora.jpg"),
            color: "#000000",
        },
        // Blast
        81457 => ChainInfo {
            name: "Blast",
            symbol: "ETH",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_blast.jpg"),
            color: "#FCFC03",
        },
        // Celo
        42220 => ChainInfo {
            name: "Celo",
            symbol: "CELO",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_celo.jpg"),
            color: "#35D07F",
        },
        // Moonbeam
        1284 => ChainInfo {
            name: "Moonbeam",
            symbol: "GLMR",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_moonbeam.jpg"),
            color: "#53CBC9",
        },
        // Moonriver
        1285 => ChainInfo {
            name: "Moonriver",
            symbol: "MOVR",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_moonriver.jpg"),
            color: "#F2B705",
        },
        // Cronos
        25 => ChainInfo {
            name: "Cronos",
            symbol: "CRO",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_cronos.jpg"),
            color: "#002D74",
        },
        // Aurora
        1313161554 => ChainInfo {
            name: "Aurora",
            symbol: "ETH",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_aurora.jpg"),
            color: "#70D44B",
        },
        // Mantle
        5000 => ChainInfo {
            name: "Mantle",
            symbol: "MNT",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_mantle.jpg"),
            color: "#000000",
        },
        // Mode
        34443 => ChainInfo {
            name: "Mode",
            symbol: "ETH",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_mode.jpg"),
            color: "#DFFE00",
        },
        // Metis
        1088 => ChainInfo {
            name: "Metis",
            symbol: "METIS",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_metis.jpg"),
            color: "#00DACC",
        },
        // Kava
        2222 => ChainInfo {
            name: "Kava",
            symbol: "KAVA",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_kava.jpg"),
            color: "#FF564F",
        },
        // Filecoin
        314 => ChainInfo {
            name: "Filecoin",
            symbol: "FIL",
            icon_url: Some("https://icons.llamao.fi/icons/chains/rsz_filecoin.jpg"),
            color: "#0090FF",
        },
        // Unknown chain - generic fallback
        _ => ChainInfo {
            name: "Unknown",
            symbol: "ETH",
            icon_url: None,
            color: "#808080",
        },
    }
}
