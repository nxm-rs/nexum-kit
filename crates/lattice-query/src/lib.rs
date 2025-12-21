//! Framework-agnostic query cache with stale-while-revalidate semantics.
//!
//! This crate provides a generic caching layer for async queries, inspired by
//! TanStack Query but designed for Rust's async ecosystem.
//!
//! # Features
//!
//! - **Stale-while-revalidate**: Return cached data immediately while fetching fresh data
//! - **Request deduplication**: Multiple callers for the same key share a single request
//! - **Flexible invalidation**: Invalidate by key, pattern, chain ID, or address
//! - **Framework-agnostic**: Use with any async runtime (Leptos, Dioxus, Yew, native)
//!
//! # Example
//!
//! ```rust,ignore
//! use lattice_query::{QueryCache, QueryKey, QueryOptions};
//!
//! let cache = QueryCache::new();
//!
//! // Check cache
//! if let Some(entry) = cache.get::<u64>(&key) {
//!     if entry.is_stale() {
//!         // Trigger background refetch
//!     }
//!     return entry.data;
//! }
//!
//! // Fetch and cache
//! let data = fetch_data().await?;
//! cache.set(key, data, &QueryOptions::volatile());
//! ```

mod cache;
mod entry;
mod error;
mod key;
mod options;

pub use cache::QueryCache;
pub use entry::CacheEntry;
pub use error::QueryError;
pub use key::QueryKey;
pub use options::QueryOptions;
