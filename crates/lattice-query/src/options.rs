//! Query options for cache behavior configuration.

use std::time::Duration;

/// Configuration for a query.
#[derive(Clone, Debug)]
pub struct QueryOptions {
    /// Time until data is considered stale (triggers background refetch).
    pub stale_time: Duration,

    /// Time until cached data expires completely (must refetch).
    pub cache_time: Duration,

    /// Refetch when window regains focus.
    pub refetch_on_focus: bool,

    /// Refetch interval (None = no automatic refetch).
    pub refetch_interval: Option<Duration>,

    /// Number of retry attempts for failed queries.
    pub retry_count: u32,

    /// Base delay between retries (doubles each retry).
    pub retry_delay: Duration,
}

impl Default for QueryOptions {
    fn default() -> Self {
        Self {
            stale_time: Duration::from_secs(30),
            cache_time: Duration::from_secs(300), // 5 minutes
            refetch_on_focus: true,
            refetch_interval: None,
            retry_count: 3,
            retry_delay: Duration::from_secs(1),
        }
    }
}

impl QueryOptions {
    /// Create options for data that rarely changes (like ENS names).
    pub fn stable() -> Self {
        Self {
            stale_time: Duration::from_secs(300),  // 5 minutes
            cache_time: Duration::from_secs(3600), // 1 hour
            refetch_on_focus: false,
            ..Default::default()
        }
    }

    /// Create options for frequently changing data (like balances).
    pub fn volatile() -> Self {
        Self {
            stale_time: Duration::from_secs(15),
            cache_time: Duration::from_secs(60),
            refetch_on_focus: true,
            ..Default::default()
        }
    }

    /// Create options that disable caching entirely.
    ///
    /// Use for queries where the result depends heavily on current state
    /// and caching would return stale/incorrect data.
    pub fn no_cache() -> Self {
        Self {
            stale_time: Duration::ZERO,
            cache_time: Duration::ZERO,
            refetch_on_focus: false,
            refetch_interval: None,
            ..Default::default()
        }
    }

    /// Set the stale time.
    pub fn with_stale_time(mut self, duration: Duration) -> Self {
        self.stale_time = duration;
        self
    }

    /// Set the cache time.
    pub fn with_cache_time(mut self, duration: Duration) -> Self {
        self.cache_time = duration;
        self
    }

    /// Enable or disable refetch on window focus.
    pub fn with_refetch_on_focus(mut self, enabled: bool) -> Self {
        self.refetch_on_focus = enabled;
        self
    }

    /// Set the refetch interval.
    pub fn with_refetch_interval(mut self, interval: Option<Duration>) -> Self {
        self.refetch_interval = interval;
        self
    }
}
