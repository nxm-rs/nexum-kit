//! [`Signer`] implementation for [`Eip1193`].

use alloy::dyn_abi::eip712::TypedData;
use alloy::hex;
use alloy::primitives::{Address, ChainId, Signature, B256};
use alloy::signers::Signer;
use async_trait::async_trait;

use crate::Eip1193;

/// Signer that delegates to an [EIP-1193] browser wallet.
///
/// The signer reads the current address and chain ID from the underlying
/// [`Eip1193`] provider's shared state. When the provider's state is updated
/// (e.g., from wallet events), the signer automatically reflects those changes.
///
/// [EIP-1193]: https://eips.ethereum.org/EIPS/eip-1193
#[derive(Clone, Debug)]
pub struct Eip1193Signer {
    eip1193: Eip1193,
}

unsafe impl Send for Eip1193Signer {}
unsafe impl Sync for Eip1193Signer {}

impl Eip1193Signer {
    /// Creates a new signer.
    ///
    /// The signer shares state with the provided `Eip1193` instance.
    /// Address and chain ID are read dynamically from the provider.
    pub fn new(eip1193: Eip1193) -> Self {
        Self { eip1193 }
    }

    /// Returns a reference to the underlying EIP-1193 provider.
    pub fn eip1193(&self) -> &Eip1193 {
        &self.eip1193
    }
}

#[async_trait(?Send)]
impl Signer<Signature> for Eip1193Signer {
    async fn sign_hash(&self, hash: &B256) -> Result<Signature, alloy::signers::Error> {
        // Address is guaranteed to exist since signer() checks this
        let address = self.eip1193.address().unwrap();

        let params = (
            format!("{:?}", address),
            format!("0x{}", hex::encode(hash)),
        );

        let sig_str: String = self
            .eip1193
            .request("eth_sign", params)
            .await
            .map_err(|e| alloy::signers::Error::other(format!("{:?}", e)))?;

        sig_str
            .parse()
            .map_err(|e| alloy::signers::Error::other(format!("{}", e)))
    }

    async fn sign_message(&self, message: &[u8]) -> Result<Signature, alloy::signers::Error> {
        // Address is guaranteed to exist since signer() checks this
        let address = self.eip1193.address().unwrap();

        let params = (
            format!("0x{}", hex::encode(message)),
            format!("{:?}", address),
        );

        let sig_str: String = self
            .eip1193
            .request("personal_sign", params)
            .await
            .map_err(|e| alloy::signers::Error::other(format!("{:?}", e)))?;

        sig_str
            .parse()
            .map_err(|e| alloy::signers::Error::other(format!("{}", e)))
    }

    fn address(&self) -> Address {
        // Address is guaranteed to exist since signer() checks this
        self.eip1193.address().unwrap()
    }

    fn chain_id(&self) -> Option<ChainId> {
        self.eip1193.chain_id()
    }

    fn set_chain_id(&mut self, chain_id: Option<ChainId>) {
        if let Some(id) = chain_id {
            self.eip1193.set_chain_id(id);
        }
    }

    async fn sign_dynamic_typed_data(
        &self,
        payload: &TypedData,
    ) -> Result<Signature, alloy::signers::Error> {
        // Address is guaranteed to exist since signer() checks this
        let address = self.eip1193.address().unwrap();

        let payload_json = serde_json::to_string(payload)
            .map_err(|e| alloy::signers::Error::other(format!("{}", e)))?;

        let params = (format!("{:?}", address), payload_json);

        let sig_str: String = self
            .eip1193
            .request("eth_signTypedData_v4", params)
            .await
            .map_err(|e| alloy::signers::Error::other(format!("{:?}", e)))?;

        sig_str
            .parse()
            .map_err(|e| alloy::signers::Error::other(format!("{}", e)))
    }
}
