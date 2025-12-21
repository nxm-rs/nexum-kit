//! Provider layers for enhanced RPC functionality.
//!
//! This module provides alloy `ProviderLayer` implementations for:
//! - **Caching**: LRU cache for immutable RPC responses (transactions, receipts)
//! - **Deduplication**: Fan-out for identical in-flight requests
//!
//! # Usage
//!
//! ```rust,ignore
//! use alloy::providers::ProviderBuilder;
//! use lattice_core::provider::{CacheLayer, DeduplicationProviderLayer};
//!
//! let provider = ProviderBuilder::new()
//!     .layer(DeduplicationProviderLayer::new())
//!     .layer(CacheLayer::new(1000))
//!     .connect_http(url);
//! ```

mod cache;
mod dedup;

pub use cache::{CacheLayer, CacheProvider, SharedCache};
pub use dedup::{DeduplicationProviderLayer, DeduplicationProvider};
