//! Context functions for idiomatic Rust API.
//!
//! This module provides context functions that replace the old React-style `use_*` hooks.
//! These functions use the QueryCache for efficient caching and deduplication.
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
//!
//! #[component]
//! fn AccountInfo() -> impl IntoView {
//!     let state = account_state();
//!     let bal = balance(state.address);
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

mod balance;
mod ens;

pub use balance::{balance, balance_on_chain};
pub use ens::{ens_name, ens_address, ens_avatar};
