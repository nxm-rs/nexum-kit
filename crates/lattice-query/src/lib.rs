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
//! - **Pluggable storage**: Use in-memory, localStorage, or custom backends
//! - **Framework-agnostic**: Define your own reactive state types
//! - **Domain-agnostic**: Define your own key types
//!
//! # Architecture
//!
//! The crate is built around traits that can be implemented for different frameworks:
//!
//! - [`QueryKey`]: Trait for cache keys (blanket impl for `Clone + Hash + Eq + ...`)
//! - [`CacheStorage`]: Trait for storage backends (memory, localStorage, etc.)
//! - [`QueryState`]: Trait for reactive state (Leptos signals, Dioxus signals, etc.)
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
//! // Create a cache (uses MemoryStorage by default)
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
//!
//! # Custom Storage
//!
//! ```rust,ignore
//! use lattice_query::{QueryCache, CacheStorage, MemoryStorage};
//!
//! // Use custom storage
//! let storage = MyLocalStorage::new();
//! let cache: QueryCache<MyKey, MyLocalStorage<MyKey>> = QueryCache::with_storage(storage);
//! ```

mod cache;
mod entry;
mod error;
mod key;
mod memory;
mod options;
mod state;
mod storage;

pub use cache::QueryCache;
pub use entry::CacheEntry;
pub use error::QueryError;
pub use key::QueryKey;
pub use memory::MemoryStorage;
pub use options::QueryOptions;
pub use state::{QueryState, QueryStateExt};
pub use storage::CacheStorage;
