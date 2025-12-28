//! Common imports for NexumKit applications

pub use crate::components::{
    ConnectButton, NexumKitProvider,
    AccountStatus, ChainStatus, ResponsiveValue, ConnectButtonDefaults,
};
pub use crate::components::primitives::{Box, Text, BoxDisplay, BoxFontWeight, BoxTextAlign, QrCode};
pub use crate::theme::{Theme, ThemeContext, LightTheme, DarkTheme, MidnightTheme, ThemeOptions, theme};
pub use crate::context::{balance, ens_name, ens_address, ens_avatar};
pub use crate::state::{use_transaction_store, TransactionStatus};
pub use lattice_leptos::{LatticeState, lattice_state};
pub use lattice_core::ConnectionStatus;
pub use crate::auth::{SiweBackend, HttpSiweBackend, SiweAdapter};
pub use lattice_leptos::{
    AuthenticationProvider, AuthenticationStatus,
    auth_status, is_authenticated,
};
pub use crate::config::{NexumKitConfig, ChainConfig, chains};
pub use crate::i18n::{use_i18n, Locale};
pub use lattice_query::{QueryCache, QueryError, QueryOptions};
pub use lattice_leptos::QueryState;
pub use leptos::prelude::*;
pub use std::collections::HashMap;

#[cfg(target_arch = "wasm32")]
pub use alloy_eip1193::Eip1193Signer;
