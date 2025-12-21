//! Query state trait for reactive frameworks.
//!
//! This module defines the `QueryState` trait that abstracts how query
//! state is exposed to UI frameworks. Each framework implements this
//! trait using its own reactive primitives.

/// Observable query state for reactive frameworks.
///
/// This trait defines the interface for query state that UI frameworks
/// can observe and react to. Each framework provides its own implementation
/// using framework-specific reactive primitives (signals, atoms, etc.).
///
/// # Type Parameters
///
/// - `T`: The data type being queried
///
/// # Associated Types
///
/// - `Data`: Reactive wrapper for `Option<T>` (e.g., `Signal<Option<T>>`)
/// - `Bool`: Reactive wrapper for `bool` (e.g., `Signal<bool>`)
/// - `Error`: Reactive wrapper for `Option<QueryError>` (e.g., `Signal<Option<QueryError>>`)
///
/// # Example
///
/// ```rust,ignore
/// use lattice_query::{QueryState, QueryError};
/// use leptos::prelude::*;
///
/// #[derive(Clone)]
/// struct LeptosQueryState<T: Clone + 'static> {
///     data: RwSignal<Option<T>>,
///     is_fetching: RwSignal<bool>,
///     is_stale: RwSignal<bool>,
///     error: RwSignal<Option<QueryError>>,
///     refetch_fn: StoredValue<Callback<()>>,
/// }
///
/// impl<T: Clone + Send + Sync + 'static> QueryState<T> for LeptosQueryState<T> {
///     type Data = Signal<Option<T>>;
///     type Bool = Signal<bool>;
///     type Error = Signal<Option<QueryError>>;
///
///     fn data(&self) -> Self::Data { self.data.into() }
///     fn is_fetching(&self) -> Self::Bool { self.is_fetching.into() }
///     fn is_stale(&self) -> Self::Bool { self.is_stale.into() }
///     fn error(&self) -> Self::Error { self.error.into() }
///     fn refetch(&self) { self.refetch_fn.get_value().run(()); }
/// }
/// ```
pub trait QueryState<T>: Clone {
    /// Reactive wrapper for the query data.
    type Data: Clone;

    /// Reactive wrapper for boolean flags.
    type Bool: Clone;

    /// Reactive wrapper for the error state.
    type Error: Clone;

    /// Get the current data (may be stale during refetch).
    fn data(&self) -> Self::Data;

    /// Check if a fetch is currently in progress.
    fn is_fetching(&self) -> Self::Bool;

    /// Check if the data is stale (background refetch triggered).
    fn is_stale(&self) -> Self::Bool;

    /// Get the last error, if any.
    fn error(&self) -> Self::Error;

    /// Trigger a manual refetch.
    fn refetch(&self);
}

/// Extension trait for QueryState with convenience methods.
///
/// These methods provide common patterns that work across all QueryState
/// implementations. They require the framework's reactive types to be
/// readable in a non-reactive context.
pub trait QueryStateExt<T>: QueryState<T> {
    /// Check if data is available.
    fn has_data(&self) -> bool;

    /// Check if in initial loading state (fetching with no data).
    fn is_loading(&self) -> bool;

    /// Check if there was an error.
    fn has_error(&self) -> bool;
}
