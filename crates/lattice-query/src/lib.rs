//! Framework-agnostic query cache with stale-while-revalidate semantics.
//!
//! This crate provides a generic caching layer for async queries, inspired by
//! TanStack Query but designed for Rust's async ecosystem.
//!
//! # Features
//!
//! - **Stale-while-revalidate**: Return cached data immediately while fetching fresh data
//! - **Request deduplication**: Multiple callers for the same key share a single request
//! - **Flexible invalidation**: Invalidate by key or predicate
//! - **Framework-agnostic**: Use with any async runtime (Leptos, Dioxus, Yew, native)
//! - **Domain-agnostic**: Define your own key types - no Ethereum dependency
//!
//! # Example
//!
//! ```rust
//! use lattice_query::{QueryCache, QueryOptions};
//!
//! // Define your domain-specific keys
//! #[derive(Clone, Debug, PartialEq, Eq, Hash)]
//! enum MyKey {
//!     User(u64),
//!     Post { id: u64, include_comments: bool },
//! }
//!
//! // Create a cache
//! let cache: QueryCache<MyKey> = QueryCache::new();
//!
//! // Cache some data
//! cache.set(MyKey::User(1), "Alice".to_string(), &QueryOptions::default());
//!
//! // Retrieve from cache
//! if let Some(entry) = cache.get::<String>(&MyKey::User(1)) {
//!     if entry.is_stale() {
//!         // Trigger background refetch
//!     }
//!     println!("Got: {}", entry.data);
//! }
//!
//! // Invalidate matching keys
//! cache.invalidate_matching(|key| matches!(key, MyKey::User(_)));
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
