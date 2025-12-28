//! EIP-1193 signer implementation.

use alloy::dyn_abi::eip712::TypedData;
use alloy::hex;
use alloy::network::Ethereum;
use alloy::primitives::{Address, ChainId, Signature, B256};
use alloy::providers::RootProvider;
use alloy::signers::Signer;
use async_trait::async_trait;
use wasm_bindgen::prelude::*;

use crate::error::Eip1193Error;
use crate::transport::Eip1193Transport;
use crate::Eip1193 as Eip1193Ext;

/// Signer that delegates to an [EIP-1193] browser wallet.
///
/// Implements `personal_sign` and `eth_signTypedData_v4` via the browser wallet.
/// For transactions, use [`Eip1193Provider`](crate::Eip1193Provider) instead.
///
/// [EIP-1193]: https://eips.ethereum.org/EIPS/eip-1193
#[derive(Clone, Debug)]
pub struct Eip1193Signer {
    transport: Eip1193Transport,
    address: Address,
    chain_id: Option<ChainId>,
}

// WASM is single-threaded
unsafe impl Send for Eip1193Signer {}
unsafe impl Sync for Eip1193Signer {}

impl Eip1193Signer {
    /// Creates a new signer from an ethereum provider object.
    pub fn new(ethereum: JsValue, address: Address) -> Self {
        Self {
            transport: Eip1193Transport::new(ethereum),
            address,
            chain_id: None,
        }
    }

    /// Creates a new signer with a specific chain ID.
    pub fn new_with_chain_id(ethereum: JsValue, address: Address, chain_id: ChainId) -> Self {
        Self {
            transport: Eip1193Transport::new(ethereum),
            address,
            chain_id: Some(chain_id),
        }
    }

    /// Creates a signer from `window.ethereum`, requesting account access.
    pub async fn from_window() -> Result<Self, Eip1193Error> {
        let ethereum = Eip1193Transport::get_ethereum()?;
        let transport = Eip1193Transport::new(ethereum.clone());

        let client = transport.clone().into_client();
        let provider = RootProvider::<Ethereum>::new(client);

        let accounts = provider.request_accounts().await.map_err(|e| {
            Eip1193Error::from_transport_error(&e)
                .unwrap_or_else(|| Eip1193Error::JsError(format!("{:?}", e)))
        })?;

        let address = accounts
            .first()
            .copied()
            .ok_or_else(|| Eip1193Error::JsError("No accounts available".to_string()))?;

        let chain_id_hex: String = transport
            .request("eth_chainId", Vec::<String>::new())
            .await?;
        let chain_id = u64::from_str_radix(chain_id_hex.trim_start_matches("0x"), 16)
            .map_err(|e| Eip1193Error::SerializationError(format!("Invalid chain ID: {}", e)))?;

        Ok(Self::new_with_chain_id(ethereum, address, chain_id))
    }

    /// Returns a reference to the ethereum provider object.
    pub fn ethereum(&self) -> &JsValue {
        self.transport.ethereum()
    }

    /// Refreshes the chain ID from the wallet.
    pub async fn refresh_chain_id(&mut self) -> Result<ChainId, Eip1193Error> {
        let chain_id_hex: String = self
            .transport
            .request("eth_chainId", Vec::<String>::new())
            .await?;

        let chain_id = u64::from_str_radix(chain_id_hex.trim_start_matches("0x"), 16)
            .map_err(|e| Eip1193Error::SerializationError(format!("Invalid chain ID: {}", e)))?;

        self.chain_id = Some(chain_id);
        Ok(chain_id)
    }

    /// Validates that the signer's chain ID matches the expected chain.
    pub fn validate_chain_id(&self, expected: ChainId) -> Result<(), Eip1193Error> {
        if let Some(current) = self.chain_id {
            if current != expected {
                return Err(Eip1193Error::ChainDisconnected(expected));
            }
        }
        Ok(())
    }
}

#[cfg(target_family = "wasm")]
#[async_trait(?Send)]
impl Signer<Signature> for Eip1193Signer {
    async fn sign_hash(&self, hash: &B256) -> Result<Signature, alloy::signers::Error> {
        let params = (
            format!("{:?}", self.address),
            format!("0x{}", hex::encode(hash)),
        );

        let sig_str: String = self
            .transport
            .request("eth_sign", params)
            .await
            .map_err(|e| alloy::signers::Error::other(format!("{:?}", e)))?;

        sig_str
            .parse()
            .map_err(|e| alloy::signers::Error::other(format!("{}", e)))
    }

    async fn sign_message(&self, message: &[u8]) -> Result<Signature, alloy::signers::Error> {
        let params = (
            format!("0x{}", hex::encode(message)),
            format!("{:?}", self.address),
        );

        let sig_str: String = self
            .transport
            .request("personal_sign", params)
            .await
            .map_err(|e| alloy::signers::Error::other(format!("{:?}", e)))?;

        sig_str
            .parse()
            .map_err(|e| alloy::signers::Error::other(format!("{}", e)))
    }

    fn address(&self) -> Address {
        self.address
    }

    fn chain_id(&self) -> Option<ChainId> {
        self.chain_id
    }

    fn set_chain_id(&mut self, chain_id: Option<ChainId>) {
        self.chain_id = chain_id;
    }

    async fn sign_dynamic_typed_data(
        &self,
        payload: &TypedData,
    ) -> Result<Signature, alloy::signers::Error> {
        let payload_json = serde_json::to_string(payload)
            .map_err(|e| alloy::signers::Error::other(format!("{}", e)))?;

        let params = (format!("{:?}", self.address), payload_json);

        let sig_str: String = self
            .transport
            .request("eth_signTypedData_v4", params)
            .await
            .map_err(|e| alloy::signers::Error::other(format!("{:?}", e)))?;

        sig_str
            .parse()
            .map_err(|e| alloy::signers::Error::other(format!("{}", e)))
    }
}
