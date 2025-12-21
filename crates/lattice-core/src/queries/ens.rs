//! ENS queries (always use mainnet).

use std::time::Duration;

use alloy::primitives::Address;
use alloy::ens::ProviderEnsExt;
use alloy::providers::ProviderBuilder;
use lattice_query::{QueryError, QueryOptions};

use crate::{EthQueryKey, Provider};
use super::EthQuery;

const DEFAULT_MAINNET_RPC: &str = "https://eth.llamarpc.com";

/// Query for resolving an address to its ENS name (reverse lookup).
#[derive(Clone, Debug)]
pub struct EnsNameQuery {
    pub mainnet_rpc: Option<String>,
}

impl Default for EnsNameQuery {
    fn default() -> Self {
        Self { mainnet_rpc: None }
    }
}

#[cfg_attr(target_family = "wasm", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_family = "wasm"), async_trait::async_trait)]
impl EthQuery for EnsNameQuery {
    type Output = String;
    type Args = Address;

    fn key(&self, address: &Self::Args, _chain_id: u64) -> EthQueryKey {
        EthQueryKey::EnsName { address: *address }
    }

    async fn fetch<P>(
        &self,
        address: Self::Args,
        _provider: P,
    ) -> Result<Self::Output, QueryError>
    where
        P: Provider + Clone + Send + Sync + 'static,
    {
        let rpc = self.mainnet_rpc.as_deref().unwrap_or(DEFAULT_MAINNET_RPC);
        let provider = ProviderBuilder::new()
            .connect(rpc)
            .await
            .map_err(|e| QueryError::Rpc(e.to_string()))?;

        provider
            .lookup_address(&address)
            .await
            .map_err(|e| QueryError::Rpc(e.to_string()))
    }

    fn options(&self) -> QueryOptions {
        QueryOptions::stable()
    }
}

/// Query for resolving an ENS name to its address (forward lookup).
#[derive(Clone, Debug)]
pub struct EnsAddressQuery {
    pub mainnet_rpc: Option<String>,
}

impl Default for EnsAddressQuery {
    fn default() -> Self {
        Self { mainnet_rpc: None }
    }
}

#[cfg_attr(target_family = "wasm", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_family = "wasm"), async_trait::async_trait)]
impl EthQuery for EnsAddressQuery {
    type Output = Address;
    type Args = String;

    fn key(&self, name: &Self::Args, _chain_id: u64) -> EthQueryKey {
        EthQueryKey::EnsAddress { name: name.clone() }
    }

    async fn fetch<P>(
        &self,
        name: Self::Args,
        _provider: P,
    ) -> Result<Self::Output, QueryError>
    where
        P: Provider + Clone + Send + Sync + 'static,
    {
        if name.is_empty() || !name.contains('.') {
            return Err(QueryError::NotFound("Invalid ENS name".to_string()));
        }

        let rpc = self.mainnet_rpc.as_deref().unwrap_or(DEFAULT_MAINNET_RPC);
        let provider = ProviderBuilder::new()
            .connect(rpc)
            .await
            .map_err(|e| QueryError::Rpc(e.to_string()))?;

        let addr = provider
            .resolve_name(&name)
            .await
            .map_err(|e| QueryError::Rpc(e.to_string()))?;

        if addr == Address::ZERO {
            return Err(QueryError::NotFound(format!("No address for {}", name)));
        }

        Ok(addr)
    }

    fn options(&self) -> QueryOptions {
        QueryOptions::stable()
    }
}

/// Query for fetching an ENS avatar URL.
#[derive(Clone, Debug)]
pub struct EnsAvatarQuery {
    pub mainnet_rpc: Option<String>,
}

impl Default for EnsAvatarQuery {
    fn default() -> Self {
        Self { mainnet_rpc: None }
    }
}

#[cfg_attr(target_family = "wasm", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_family = "wasm"), async_trait::async_trait)]
impl EthQuery for EnsAvatarQuery {
    type Output = String;
    type Args = Address;

    fn key(&self, address: &Self::Args, _chain_id: u64) -> EthQueryKey {
        EthQueryKey::EnsAvatar { address: *address }
    }

    async fn fetch<P>(
        &self,
        address: Self::Args,
        _provider: P,
    ) -> Result<Self::Output, QueryError>
    where
        P: Provider + Clone + Send + Sync + 'static,
    {
        let rpc = self.mainnet_rpc.as_deref().unwrap_or(DEFAULT_MAINNET_RPC);
        let provider = ProviderBuilder::new()
            .connect(rpc)
            .await
            .map_err(|e| QueryError::Rpc(e.to_string()))?;

        let name = provider
            .lookup_address(&address)
            .await
            .map_err(|e| QueryError::Rpc(e.to_string()))?;

        let avatar = provider
            .lookup_txt(&name, "avatar")
            .await
            .map_err(|e| QueryError::Rpc(e.to_string()))?;

        if avatar.is_empty() {
            return Err(QueryError::NotFound(format!("No avatar for {}", name)));
        }

        Ok(avatar)
    }

    fn options(&self) -> QueryOptions {
        QueryOptions::stable()
            .with_stale_time(Duration::from_secs(600))
            .with_cache_time(Duration::from_secs(3600))
    }
}
