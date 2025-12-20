//! Query state types for cache entries and query results.

use std::time::Duration;

use leptos::prelude::*;
use web_time::Instant;

use super::QueryError;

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

/// Query state exposed to components.
///
/// This is the return type of context functions like `balance()`, `ens_name()`, etc.
#[derive(Clone, Copy)]
pub struct QueryState<T: Clone + Send + Sync + 'static> {
    /// The current data (may be stale).
    pub data: Signal<Option<T>>,

    /// Whether we're currently fetching.
    pub is_fetching: Signal<bool>,

    /// Whether the data is stale (background refetch in progress).
    pub is_stale: Signal<bool>,

    /// Last error, if any.
    pub error: Signal<Option<QueryError>>,

    /// Manually trigger a refetch.
    pub refetch: StoredValue<Callback<()>>,
}

impl<T: Clone + Send + Sync + 'static> QueryState<T> {
    /// Create a new QueryState with the given signals.
    pub fn new(
        data: RwSignal<Option<T>>,
        is_fetching: RwSignal<bool>,
        is_stale: RwSignal<bool>,
        error: RwSignal<Option<QueryError>>,
        refetch: Callback<()>,
    ) -> Self {
        Self {
            data: data.into(),
            is_fetching: is_fetching.into(),
            is_stale: is_stale.into(),
            error: error.into(),
            refetch: StoredValue::new(refetch),
        }
    }

    /// Trigger a manual refetch.
    pub fn refetch(&self) {
        self.refetch.get_value().run(());
    }

    /// Check if data is available (not None).
    pub fn has_data(&self) -> bool {
        self.data.get().is_some()
    }

    /// Check if in loading state (fetching and no data).
    pub fn is_loading(&self) -> bool {
        self.is_fetching.get() && self.data.get().is_none()
    }
}
