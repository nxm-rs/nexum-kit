//! Context functions for idiomatic Rust API.
//!
//! This module re-exports context functions from `lattice-leptos` and provides
//! NexumKit-specific convenience functions.
//!
//! # Naming Convention
//!
//! Following idiomatic Rust naming:
//! - `balance()` instead of `use_balance()`
//! - `ens_name()` instead of `use_ens_name()`
//! - etc.
//!
//! # Example
//!
//! ```rust,ignore
//! use nexum_kit::context::{balance, ens_name};
//! use lattice_leptos::lattice_state;
//!
//! #[component]
//! fn AccountInfo() -> impl IntoView {
//!     let state = lattice_state();
//!     let bal = balance(state.address).build();
//!     let name = ens_name(state.address);
//!
//!     view! {
//!         <div>
//!             <Show when=move || bal.is_loading()>
//!                 "Loading balance..."
//!             </Show>
//!             {move || bal.data.get().map(|b| format!("{} ETH", format_ether(b)))}
//!         </div>
//!         <div>
//!             {move || name.data.get().unwrap_or_else(|| "No ENS name".to_string())}
//!         </div>
//!     }
//! }
//! ```

// Re-export all context functions from lattice-leptos
pub use lattice_leptos::context::{
    // Account state
    account, address, chain, chain_id,
    is_connected, is_connecting, is_reconnecting,
    connection_status,
    // Query functions and builders
    balance, BalanceBuilder,
    block, BlockBuilder, block_number, block_transaction_count,
    gas_price, estimate_gas,
    transaction_count, TransactionCountBuilder,
    transaction, transaction_receipt, transaction_confirmations,
    storage_at, StorageAtBuilder,
    bytecode, BytecodeBuilder,
    proof, ProofBuilder,
    read_contract, read_contract_raw,
    // ENS
    ens_name, ens_address, ens_avatar, ens_resolver, ens_text,
};
