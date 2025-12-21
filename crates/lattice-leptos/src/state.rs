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
#[derive(Clone, Copy)]
pub struct LeptosQueryState<T: Clone + Send + Sync + 'static> {
    /// The current data (may be stale during refetch).
    data_signal: RwSignal<Option<T>>,

    /// Whether a fetch is currently in progress.
    is_fetching_signal: RwSignal<bool>,

    /// Whether the data is stale (background refetch triggered).
    is_stale_signal: RwSignal<bool>,

    /// Last error, if any.
    error_signal: RwSignal<Option<QueryError>>,

    /// Callback to manually trigger a refetch.
    refetch_callback: StoredValue<Callback<()>>,
}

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
            data_signal: data,
            is_fetching_signal: is_fetching,
            is_stale_signal: is_stale,
            error_signal: error,
            refetch_callback: StoredValue::new(refetch),
        }
    }

    /// Get the data signal for direct access.
    pub fn data_signal(&self) -> RwSignal<Option<T>> {
        self.data_signal
    }

    /// Get the is_fetching signal for direct access.
    pub fn is_fetching_signal(&self) -> RwSignal<bool> {
        self.is_fetching_signal
    }

    /// Get the is_stale signal for direct access.
    pub fn is_stale_signal(&self) -> RwSignal<bool> {
        self.is_stale_signal
    }

    /// Get the error signal for direct access.
    pub fn error_signal(&self) -> RwSignal<Option<QueryError>> {
        self.error_signal
    }
}

impl<T: Clone + Send + Sync + 'static> QueryState<T> for LeptosQueryState<T> {
    type Data = Signal<Option<T>>;
    type Bool = Signal<bool>;
    type Error = Signal<Option<QueryError>>;

    fn data(&self) -> Self::Data {
        self.data_signal.into()
    }

    fn is_fetching(&self) -> Self::Bool {
        self.is_fetching_signal.into()
    }

    fn is_stale(&self) -> Self::Bool {
        self.is_stale_signal.into()
    }

    fn error(&self) -> Self::Error {
        self.error_signal.into()
    }

    fn refetch(&self) {
        self.refetch_callback.get_value().run(());
    }
}

impl<T: Clone + Send + Sync + 'static> QueryStateExt<T> for LeptosQueryState<T> {
    fn has_data(&self) -> bool {
        self.data_signal.get().is_some()
    }

    fn is_loading(&self) -> bool {
        self.is_fetching_signal.get() && self.data_signal.get().is_none()
    }

    fn has_error(&self) -> bool {
        self.error_signal.get().is_some()
    }
}
