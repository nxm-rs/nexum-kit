//! Leptos-specific query state types.

use leptos::prelude::*;

use super::QueryError;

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
    refetch_callback: StoredValue<Callback<()>>,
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
            refetch_callback: StoredValue::new(refetch),
        }
    }

    /// Trigger a manual refetch.
    pub fn refetch(&self) {
        self.refetch_callback.get_value().run(());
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
