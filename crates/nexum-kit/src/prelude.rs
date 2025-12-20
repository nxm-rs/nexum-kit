//! Common imports for NexumKit applications

pub use crate::components::{
    ConnectButton, NexumKitProvider,
    AccountStatus, ChainStatus, ResponsiveValue, ConnectButtonDefaults,
};
pub use crate::components::primitives::{Box, Text, BoxDisplay, BoxFontWeight, BoxTextAlign, QrCode};
pub use crate::theme::{Theme, LightTheme, DarkTheme, MidnightTheme, ThemeOptions};
pub use crate::hooks::{use_balance, use_ens_name};
pub use crate::state::{account_state, AccountState, AccountProvider, ConnectionStatus, use_transaction_store, TransactionStatus};
pub use crate::config::{NexumKitConfig, ChainConfig, chains};
pub use crate::i18n::{use_i18n, Locale};
pub use leptos::prelude::*;
pub use std::collections::HashMap;

#[cfg(target_arch = "wasm32")]
pub use crate::provider::Eip1193Signer;
