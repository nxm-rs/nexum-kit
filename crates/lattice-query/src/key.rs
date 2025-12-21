//! Query key trait for cache identification.

use std::fmt::Debug;
use std::hash::Hash;

/// Trait for query cache keys.
///
/// Implement this trait for your domain-specific query identifiers.
/// The cache uses the key for lookups, so it must be hashable and comparable.
///
/// # Example
///
/// Any type implementing the required traits automatically implements `QueryKey`:
///
/// ```rust
/// // This type automatically implements QueryKey via the blanket impl
/// #[derive(Clone, Debug, PartialEq, Eq, Hash)]
/// enum MyQueryKey {
///     UserProfile { user_id: u64 },
///     PostList { page: u32 },
/// }
///
/// // No manual impl needed - the blanket impl covers it!
/// ```
pub trait QueryKey: Clone + Debug + PartialEq + Eq + Hash + Send + Sync + 'static {}

// Blanket implementation for any type that satisfies the bounds
impl<T> QueryKey for T where T: Clone + Debug + PartialEq + Eq + Hash + Send + Sync + 'static {}
