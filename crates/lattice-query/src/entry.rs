//! Cache entry with metadata for staleness tracking.

use std::time::Duration;

use web_time::Instant;

use crate::QueryOptions;

/// Cache entry with metadata for staleness tracking.
#[derive(Clone, Debug)]
pub struct CacheEntry<T> {
    /// The cached data.
    pub data: T,

    /// When this entry was fetched.
    pub fetched_at: Instant,

    /// When this entry becomes stale (triggers background refetch).
    pub stale_at: Instant,

    /// When this entry expires (must refetch before use).
    pub expires_at: Option<Instant>,
}

impl<T> CacheEntry<T> {
    /// Create a new cache entry with the given options.
    pub fn new(data: T, options: &QueryOptions) -> Self {
        let now = Instant::now();
        Self {
            data,
            fetched_at: now,
            stale_at: now + options.stale_time,
            expires_at: Some(now + options.cache_time),
        }
    }

    /// Check if this entry is stale (should refetch in background).
    pub fn is_stale(&self) -> bool {
        Instant::now() >= self.stale_at
    }

    /// Check if this entry has expired (must refetch before use).
    pub fn is_expired(&self) -> bool {
        self.expires_at
            .map(|exp| Instant::now() >= exp)
            .unwrap_or(false)
    }

    /// Get the age of this entry.
    pub fn age(&self) -> Duration {
        self.fetched_at.elapsed()
    }
}
