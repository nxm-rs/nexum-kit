//! [EIP-1193] provider layer for hybrid mode.
//!
//! Routes transactions through `eth_sendTransaction` on the browser wallet
//! while delegating reads to the inner provider (typically HTTP).
//!
//! [EIP-1193]: https://eips.ethereum.org/EIPS/eip-1193

use alloy::network::{Network, TransactionBuilder};
use alloy::primitives::TxHash;
use alloy::providers::{
    PendingTransactionBuilder, Provider, ProviderLayer, RootProvider, SendableTx,
};
use alloy::transports::{TransportErrorKind, TransportResult};
use std::marker::PhantomData;
use wasm_bindgen::JsValue;

use crate::{Eip1193Error, Eip1193Transport, WalletAccess};

/// [EIP-1193] provider layer.
///
/// Wraps an ethereum provider object (`window.ethereum`) and applies it as a
/// layer that intercepts transaction sending.
///
/// # Example
///
/// ```ignore
/// use alloy::providers::ProviderBuilder;
/// use alloy_eip1193::Eip1193Layer;
///
/// let provider = ProviderBuilder::new()
///     .layer(Eip1193Layer::from_window()?)
///     .connect_http("https://eth.merkle.io".parse()?);
/// ```
///
/// [EIP-1193]: https://eips.ethereum.org/EIPS/eip-1193
pub struct Eip1193Layer {
    ethereum: JsValue,
}

impl Eip1193Layer {
    /// Creates a layer from an ethereum provider object.
    pub fn new(ethereum: JsValue) -> Self {
        Self { ethereum }
    }

    /// Creates a layer from `window.ethereum`.
    pub fn from_window() -> Result<Self, Eip1193Error> {
        Ok(Self::new(Eip1193Transport::get_ethereum()?))
    }
}

impl<P, N> ProviderLayer<P, N> for Eip1193Layer
where
    P: Provider<N>,
    N: Network,
{
    type Provider = Eip1193Provider<P, N>;

    fn layer(&self, inner: P) -> Self::Provider {
        Eip1193Provider {
            inner,
            eip1193: Eip1193Transport::new(self.ethereum.clone()),
            _network: PhantomData,
        }
    }
}

/// Provider that routes transactions through [EIP-1193].
///
/// Intercepts `send_transaction` to use `eth_sendTransaction` on the browser wallet.
/// All other methods delegate to the inner provider.
///
/// [EIP-1193]: https://eips.ethereum.org/EIPS/eip-1193
pub struct Eip1193Provider<P, N> {
    inner: P,
    eip1193: Eip1193Transport,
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

#[cfg_attr(target_family = "wasm", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_family = "wasm"), async_trait::async_trait)]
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
                // Already signed - delegate to inner provider for broadcast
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

    /// Returns a reference to the EIP-1193 transport.
    pub fn eip1193(&self) -> &Eip1193Transport {
        &self.eip1193
    }
}

impl<P: Send + Sync, N: Send + Sync> WalletAccess for Eip1193Provider<P, N> {
    fn wallet_transport(&self) -> &Eip1193Transport {
        &self.eip1193
    }
}

// WASM is single-threaded
unsafe impl<P, N> Send for Eip1193Provider<P, N> {}
unsafe impl<P, N> Sync for Eip1193Provider<P, N> {}
