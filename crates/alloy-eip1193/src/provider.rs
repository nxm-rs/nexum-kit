//! [`ProviderLayer`] implementation for [`Eip1193`].

use alloy::network::{Network, TransactionBuilder};
use alloy::primitives::TxHash;
use alloy::providers::{
    PendingTransactionBuilder, Provider, ProviderLayer, RootProvider, SendableTx,
};
use alloy::transports::{TransportErrorKind, TransportResult};
use std::marker::PhantomData;

use crate::Eip1193;

impl<P, N> ProviderLayer<P, N> for Eip1193
where
    P: Provider<N>,
    N: Network,
{
    type Provider = Eip1193Provider<P, N>;

    fn layer(&self, inner: P) -> Self::Provider {
        Eip1193Provider {
            inner,
            eip1193: self.clone(),
            _network: PhantomData,
        }
    }
}

/// Provider that routes transactions through [EIP-1193].
///
/// Intercepts `send_transaction` to use `eth_sendTransaction` on the wallet.
/// All other methods delegate to the inner provider.
///
/// [EIP-1193]: https://eips.ethereum.org/EIPS/eip-1193
pub struct Eip1193Provider<P, N> {
    inner: P,
    eip1193: Eip1193,
    _network: PhantomData<N>,
}

impl<P: Clone, N> Clone for Eip1193Provider<P, N> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
            eip1193: self.eip1193.clone(),
            _network: PhantomData,
        }
    }
}

impl<P: std::fmt::Debug, N> std::fmt::Debug for Eip1193Provider<P, N> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Eip1193Provider")
            .field("inner", &self.inner)
            .finish()
    }
}

#[async_trait::async_trait(?Send)]
impl<P, N> Provider<N> for Eip1193Provider<P, N>
where
    P: Provider<N>,
    N: Network,
{
    fn root(&self) -> &RootProvider<N> {
        self.inner.root()
    }

    async fn send_transaction_internal(
        &self,
        tx: SendableTx<N>,
    ) -> TransportResult<PendingTransactionBuilder<N>> {
        match tx {
            SendableTx::Builder(mut tx) => {
                TransactionBuilder::prep_for_submission(&mut tx);

                let tx_hash: TxHash = self
                    .eip1193
                    .request("eth_sendTransaction", vec![&tx])
                    .await
                    .map_err(TransportErrorKind::custom)?;

                Ok(PendingTransactionBuilder::new(self.root().clone(), tx_hash))
            }
            SendableTx::Envelope(envelope) => {
                self.inner
                    .send_transaction_internal(SendableTx::Envelope(envelope))
                    .await
            }
        }
    }
}

impl<P, N> Eip1193Provider<P, N> {
    /// Returns a reference to the inner provider.
    pub fn inner(&self) -> &P {
        &self.inner
    }

    /// Returns a reference to the EIP-1193 provider.
    pub fn eip1193(&self) -> &Eip1193 {
        &self.eip1193
    }
}
