//! Provider utilities and re-exports.
//!
//! This module re-exports EIP-1193 functionality and provider layers.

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
