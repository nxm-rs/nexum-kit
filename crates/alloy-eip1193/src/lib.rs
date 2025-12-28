//! [EIP-1193] provider implementation for Alloy in WASM environments.
//!
//! - [`Eip1193Transport`] - Tower Service for JSON-RPC via `window.ethereum`
//! - [`Eip1193Layer`] - Provider layer routing transactions through the wallet
//! - [`Eip1193Signer`] - Message signing via `personal_sign` and `eth_signTypedData_v4`
//!
//! # Example
//!
//! ```ignore
//! use alloy::providers::ProviderBuilder;
//! use alloy_eip1193::{Eip1193Layer, Eip1193};
//!
//! let provider = ProviderBuilder::new()
//!     .layer(Eip1193Layer::from_window()?)
//!     .connect_http("https://eth.merkle.io".parse()?);
//!
//! let accounts = provider.request_accounts().await?;
//! ```
//!
//! [EIP-1193]: https://eips.ethereum.org/EIPS/eip-1193

#![cfg_attr(not(target_family = "wasm"), allow(unused))]
#![warn(missing_docs)]

mod error;
mod provider;
mod signer;
mod traits;
mod transport;

pub use error::Eip1193Error;
pub use provider::{Eip1193Layer, Eip1193Provider};
pub use signer::Eip1193Signer;
pub use traits::{Eip1193, WalletAccess};
pub use transport::Eip1193Transport;

/// Common imports.
pub mod prelude {
    pub use crate::{Eip1193, Eip1193Error, Eip1193Layer, Eip1193Signer, Eip1193Transport};

    /// Formats a transport error into a user-friendly message.
    pub fn format_transport_error(err: &alloy::transports::TransportError) -> String {
        if let Some(eip1193_err) = crate::Eip1193Error::from_transport_error(err) {
            eip1193_err.user_message()
        } else {
            err.to_string()
        }
    }
}
