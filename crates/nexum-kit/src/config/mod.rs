//! Configuration types for NexumKit
//!
//! This module provides the builder-pattern configuration system for NexumKit,
//! including chain configuration, app metadata, and connector groups.

mod chain;
mod builder;
mod storage;
mod error;

pub use chain::{ChainConfig, ChainConfigBuilder, Currency};
pub use builder::{NexumKitConfig, NexumKitConfigBuilder, AppInfo, ConnectorGroup};
pub use storage::{Storage, LocalStorage, keys as storage_keys};
pub use error::AccountError;

// Re-export alloy_chains for convenience
pub use alloy_chains::{Chain, NamedChain};

/// Pre-defined chain configurations with default public RPC URLs
///
/// These provide sensible defaults for common chains. Override the RPC URL
/// using `ChainConfig::builder()` if you need a custom RPC provider.
pub mod chains {
    pub use super::chain::{
        mainnet, sepolia, holesky,
        polygon, polygon_amoy,
        arbitrum, arbitrum_sepolia, arbitrum_nova,
        optimism, optimism_sepolia,
        base, base_sepolia,
        gnosis, gnosis_chiado,
        avalanche, avalanche_fuji,
        bsc, bsc_testnet,
        zksync, linea, scroll, blast,
    };
}
