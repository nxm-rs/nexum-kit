//! Leptos implementation of QueryState.

use leptos::prelude::*;
use lattice_query::{QueryError, QueryState, QueryStateExt};

/// Leptos-specific query state with reactive signals.
///
/// This implements the `QueryState` trait from lattice-query using
/// Leptos signals for reactivity.
///
/// # Example
///
/// ```rust,ignore
/// let state: LeptosQueryState<U256> = query(...);
///
/// view! {
///     <Show when=move || state.is_loading()>
///         "Loading..."
///     </Show>
///     {move || state.data().get().map(|b| format!("{} ETH", b))}
///     <button on:click=move |_| state.refetch()>
///         "Refresh"
///     </button>
/// }
/// ```
pub struct LeptosQueryState<T: Clone + Send + Sync + 'static> {
    /// The current data (may be stale during refetch).
    data: RwSignal<Option<T>>,

    /// Whether a fetch is currently in progress.
    is_fetching: RwSignal<bool>,

    /// Whether the data is stale (background refetch triggered).
    is_stale: RwSignal<bool>,

    /// Last error, if any.
    error: RwSignal<Option<QueryError>>,

    /// Callback to manually trigger a refetch.
    refetch_callback: StoredValue<Callback<()>>,
}

// Manual Clone/Copy impls to avoid requiring T: Copy
impl<T: Clone + Send + Sync + 'static> Clone for LeptosQueryState<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: Clone + Send + Sync + 'static> Copy for LeptosQueryState<T> {}

impl<T: Clone + Send + Sync + 'static> LeptosQueryState<T> {
    /// Create a new LeptosQueryState with the given signals.
    pub fn new(
        data: RwSignal<Option<T>>,
        is_fetching: RwSignal<bool>,
        is_stale: RwSignal<bool>,
        error: RwSignal<Option<QueryError>>,
        refetch: Callback<()>,
    ) -> Self {
        Self {
            data,
            is_fetching,
            is_stale,
            error,
            refetch_callback: StoredValue::new(refetch),
        }
    }
}

impl<T: Clone + Send + Sync + 'static> QueryState<T> for LeptosQueryState<T> {
    type Data = Signal<Option<T>>;
    type Bool = Signal<bool>;
    type Error = Signal<Option<QueryError>>;

    fn data(&self) -> Self::Data {
        self.data.into()
    }

    fn is_fetching(&self) -> Self::Bool {
        self.is_fetching.into()
    }

    fn is_stale(&self) -> Self::Bool {
        self.is_stale.into()
    }

    fn error(&self) -> Self::Error {
        self.error.into()
    }

    fn refetch(&self) {
        self.refetch_callback.get_value().run(());
    }
}

impl<T: Clone + Send + Sync + 'static> QueryStateExt<T> for LeptosQueryState<T> {
    fn has_data(&self) -> bool {
        self.data.get().is_some()
    }

    fn is_loading(&self) -> bool {
        self.is_fetching.get() && self.data.get().is_none()
    }

    fn has_error(&self) -> bool {
        self.error.get().is_some()
    }
}
