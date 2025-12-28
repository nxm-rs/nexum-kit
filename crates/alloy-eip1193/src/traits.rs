//! Core EIP-1193 traits.

use alloy::network::Network;
use alloy::primitives::Address;
use alloy::providers::Provider;
use alloy::transports::{TransportErrorKind, TransportResult};
use async_trait::async_trait;

use crate::Eip1193Transport;

/// [EIP-1193] provider extension trait.
///
/// Provides `eth_requestAccounts` and `eth_accounts` methods on any Alloy provider.
///
/// [EIP-1193]: https://eips.ethereum.org/EIPS/eip-1193
#[async_trait(?Send)]
pub trait Eip1193<N: Network>: Send + Sync {
    /// Requests wallet accounts, prompting user authorization if needed.
    async fn request_accounts(&self) -> TransportResult<Vec<Address>>;

    /// Returns already-authorized accounts without prompting.
    async fn accounts(&self) -> TransportResult<Vec<Address>>;
}

#[async_trait(?Send)]
impl<N, P> Eip1193<N> for P
where
    N: Network,
    P: Provider<N>,
{
    async fn request_accounts(&self) -> TransportResult<Vec<Address>> {
        let accounts: Vec<String> = self.client().request("eth_requestAccounts", ()).await?;
        parse_addresses(accounts)
    }

    async fn accounts(&self) -> TransportResult<Vec<Address>> {
        let accounts: Vec<String> = self.client().request("eth_accounts", ()).await?;
        parse_addresses(accounts)
    }
}

fn parse_addresses(accounts: Vec<String>) -> TransportResult<Vec<Address>> {
    accounts
        .into_iter()
        .map(|s| {
            s.parse()
                .map_err(|_| TransportErrorKind::custom_str("Invalid address format"))
        })
        .collect()
}

/// Marker trait for types with direct wallet transport access.
///
/// Used as a bound for wallet extension traits in higher-level crates.
pub trait WalletAccess: Send + Sync {
    /// Returns a reference to the wallet transport.
    fn wallet_transport(&self) -> &Eip1193Transport;
}
