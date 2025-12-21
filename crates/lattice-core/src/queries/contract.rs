//! Contract read queries.

use alloy::primitives::{Address, Bytes};
use alloy::rpc::types::TransactionRequest;
use alloy::sol_types::SolCall;
use lattice_query::{QueryError, QueryOptions};

use crate::{EthQueryKey, Provider};
use super::EthQuery;

/// Arguments for a typed contract read.
#[derive(Clone, Debug)]
pub struct ContractCallArgs<T: SolCall> {
    pub address: Address,
    pub call: T,
}

/// Query for reading from a contract with typed ABI.
#[derive(Clone, Copy, Debug, Default)]
pub struct ReadContractQuery<T: SolCall>(std::marker::PhantomData<T>);

impl<T: SolCall> ReadContractQuery<T> {
    pub fn new() -> Self {
        Self(std::marker::PhantomData)
    }
}

#[cfg_attr(target_family = "wasm", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_family = "wasm"), async_trait::async_trait)]
impl<T> EthQuery for ReadContractQuery<T>
where
    T: SolCall + Clone + Send + Sync + 'static,
    T::Return: Clone + Send + Sync + 'static,
{
    type Output = T::Return;
    type Args = ContractCallArgs<T>;

    fn key(&self, args: &Self::Args, chain_id: u64) -> EthQueryKey {
        let data = Bytes::from(args.call.abi_encode());
        EthQueryKey::ReadContract {
            chain_id,
            address: args.address,
            data,
        }
    }

    async fn fetch<P>(
        &self,
        args: Self::Args,
        provider: P,
    ) -> Result<Self::Output, QueryError>
    where
        P: Provider + Clone + Send + Sync + 'static,
    {
        let data = Bytes::from(args.call.abi_encode());
        let tx = TransactionRequest::default()
            .to(args.address)
            .input(data.into());

        let result = provider
            .call(tx)
            .await
            .map_err(|e| QueryError::Rpc(e.to_string()))?;

        T::abi_decode_returns(&result)
            .map_err(|e| QueryError::Decode(e.to_string()))
    }

    fn options(&self) -> QueryOptions {
        QueryOptions::default()
    }
}

/// Arguments for a raw contract read.
#[derive(Clone, Debug)]
pub struct RawContractCallArgs {
    pub address: Address,
    pub data: Bytes,
}

/// Query for reading from a contract with raw bytes.
#[derive(Clone, Copy, Debug, Default)]
pub struct ReadContractRawQuery;

#[cfg_attr(target_family = "wasm", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_family = "wasm"), async_trait::async_trait)]
impl EthQuery for ReadContractRawQuery {
    type Output = Bytes;
    type Args = RawContractCallArgs;

    fn key(&self, args: &Self::Args, chain_id: u64) -> EthQueryKey {
        EthQueryKey::ReadContract {
            chain_id,
            address: args.address,
            data: args.data.clone(),
        }
    }

    async fn fetch<P>(
        &self,
        args: Self::Args,
        provider: P,
    ) -> Result<Self::Output, QueryError>
    where
        P: Provider + Clone + Send + Sync + 'static,
    {
        let tx = TransactionRequest::default()
            .to(args.address)
            .input(args.data.into());

        provider
            .call(tx)
            .await
            .map_err(|e| QueryError::Rpc(e.to_string()))
    }

    fn options(&self) -> QueryOptions {
        QueryOptions::default()
    }
}
