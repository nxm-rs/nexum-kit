//! Account context functions.
//!
//! These functions provide access to the current wallet state.

use alloy::primitives::Address;
use alloy_chains::Chain;
use leptos::prelude::*;

use lattice_core::ConnectionStatus;
use crate::{LatticeState, lattice_state};

/// Get the current wallet state.
///
/// This returns the full `LatticeState` with all signals.
/// For individual values, use the more specific functions like
/// `address()`, `chain()`, etc.
///
/// # Example
///
/// ```rust,ignore
/// let state = account();
///
/// // Access signals directly
/// let addr = state.address.get();
/// let chain = state.chain.get();
/// ```
pub fn account() -> LatticeState {
    lattice_state()
}

/// Get the current connected address.
///
/// Returns a signal that updates when the connected address changes.
///
/// # Example
///
/// ```rust,ignore
/// let addr = address();
///
/// view! {
///     {move || addr.get().map(|a| format!("{:?}", a)).unwrap_or_default()}
/// }
/// ```
pub fn address() -> Signal<Option<Address>> {
    let state = lattice_state();
    state.address.into()
}

/// Get the current chain.
///
/// Returns a signal that updates when the chain changes.
///
/// # Example
///
/// ```rust,ignore
/// let current_chain = chain();
///
/// view! {
///     {move || current_chain.get().map(|c| c.named().map(|n| n.to_string()).unwrap_or_default()).unwrap_or_default()}
/// }
/// ```
pub fn chain() -> Signal<Option<Chain>> {
    let state = lattice_state();
    state.chain.into()
}

/// Get the current chain ID.
///
/// Returns a signal that updates when the chain changes.
///
/// # Example
///
/// ```rust,ignore
/// let id = chain_id();
///
/// view! {
///     {move || id.get().map(|id| format!("Chain ID: {}", id)).unwrap_or_default()}
/// }
/// ```
pub fn chain_id() -> Signal<Option<u64>> {
    let state = lattice_state();
    Signal::derive(move || state.chain.get().map(|c| c.id()))
}

/// Check if a wallet is connected.
///
/// Returns a signal that is true when connected.
///
/// # Example
///
/// ```rust,ignore
/// let connected = is_connected();
///
/// view! {
///     <Show when=move || connected.get()>
///         "Connected!"
///     </Show>
/// }
/// ```
pub fn is_connected() -> Signal<bool> {
    let state = lattice_state();
    Signal::derive(move || state.status.get() == ConnectionStatus::Connected)
}

/// Check if currently connecting.
///
/// Returns a signal that is true during connection.
///
/// # Example
///
/// ```rust,ignore
/// let connecting = is_connecting();
///
/// view! {
///     <Show when=move || connecting.get()>
///         "Connecting..."
///     </Show>
/// }
/// ```
pub fn is_connecting() -> Signal<bool> {
    let state = lattice_state();
    Signal::derive(move || state.status.get() == ConnectionStatus::Connecting)
}

/// Check if currently reconnecting.
///
/// Returns a signal that is true during reconnection.
pub fn is_reconnecting() -> Signal<bool> {
    let state = lattice_state();
    Signal::derive(move || state.status.get() == ConnectionStatus::Reconnecting)
}

/// Get the connection status.
///
/// Returns a signal with the full connection status.
pub fn connection_status() -> Signal<ConnectionStatus> {
    let state = lattice_state();
    state.status.into()
}
