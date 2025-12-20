pub mod cache;
pub mod client;
pub mod dedup;

// Re-export EIP-1193 functionality from alloy-eip1193 crate
pub use alloy_eip1193::{
    Eip1193Transport,
    Eip1193Signer,
    ChainConfig,
    ext::Eip1193,
};

pub use cache::{CacheLayer, CacheProvider, SharedCache};
pub use client::create_http_provider;
pub use dedup::{DeduplicationProviderLayer, DeduplicationProvider};
