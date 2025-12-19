//! EIP-1193 Provider Implementation without Transport layer
//!
//! This module provides direct EIP-1193 access that bypasses the Transport layer entirely.
//! This avoids the overhead of JSON-RPC request/response wrapping since EIP-1193 already
//! provides promise-based multiplexing natively.
//!
//! ## Key Components
//!
//! - `Eip1193Direct`: Low-level direct EIP-1193 handler for raw calls
//! - `Eip1193Provider`: Provider implementation that uses direct EIP-1193 calls
//!
//! ## Design
//!
//! The `Eip1193Provider` implements the `Provider` trait, which automatically gives it
//! access to the `ext::Eip1193` trait methods through the blanket implementation.
//! This provides all wallet-specific methods like `request_accounts()`, `switch_chain()`, etc.
//!
//! ## Usage
//!
//! ```rust,ignore
//! use alloy_eip1193::{Eip1193Direct, Eip1193Provider, ext::Eip1193};
//!
//! // Create provider
//! let direct = Eip1193Direct::from_window()?;
//! let provider = Eip1193Provider::new(direct);
//!
//! // Use ext::Eip1193 trait methods (automatically available)
//! let accounts = provider.request_accounts().await?;
//! provider.switch_chain(137).await?;
//! ```

use alloy::network::{Network, Ethereum, TransactionBuilder};
use alloy::providers::{Provider, RootProvider, PendingTransactionBuilder, SendableTx};
use alloy::rpc::client::{ClientRef, WeakClient};
use alloy::transports::{TransportResult, TransportErrorKind};
use alloy::primitives::{TxHash, U256};
use alloy::eips::eip2718::Encodable2718;
use serde::{Deserialize, Serialize};
use std::marker::PhantomData;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::js_sys;
use crate::error::Eip1193Error;

/// Direct EIP-1193 handler - no Transport, no JSON-RPC
#[derive(Clone)]
pub struct Eip1193Direct {
    ethereum: JsValue,
    request_id: Arc<AtomicU64>, // Only for debugging
}

impl Eip1193Direct {
    pub fn new(ethereum: JsValue) -> Self {
        Self {
            ethereum,
            request_id: Arc::new(AtomicU64::new(1)),
        }
    }

    pub fn from_window() -> Result<Self, Eip1193Error> {
        let window = web_sys::window()
            .ok_or_else(|| Eip1193Error::JsError("No window object".to_string()))?;

        let ethereum = js_sys::Reflect::get(&window, &JsValue::from_str("ethereum"))
            .map_err(|e| Eip1193Error::from_js_value(e))?;

        if ethereum.is_undefined() || ethereum.is_null() {
            return Err(Eip1193Error::JsError("Ethereum provider not available".to_string()));
        }

        Ok(Self::new(ethereum))
    }

    /// Direct EIP-1193 call - no JSON-RPC wrapper at all
    pub async fn call<P, R>(&self, method: &str, params: P) -> TransportResult<R>
    where
        P: Serialize + Send + Sync,
        R: for<'de> Deserialize<'de> + Send + Sync,
    {
        let id = self.request_id.fetch_add(1, Ordering::SeqCst);

        let params_json = serde_json::to_string(&params)
            .map_err(|e| TransportErrorKind::custom(e))?;

        log::debug!("[{}] EIP-1193 direct: {} with params: {}", id, method, params_json);

        let params_js = js_sys::JSON::parse(&params_json)
            .map_err(|_| TransportErrorKind::custom_str("Failed to parse params"))?;

        let request_obj = js_sys::Object::new();
        js_sys::Reflect::set(&request_obj, &"method".into(), &method.into())
            .map_err(|e| TransportErrorKind::custom_str(&format!("Failed to set method: {:?}", e)))?;
        js_sys::Reflect::set(&request_obj, &"params".into(), &params_js)
            .map_err(|e| TransportErrorKind::custom_str(&format!("Failed to set params: {:?}", e)))?;

        let request_fn = js_sys::Reflect::get(&self.ethereum, &"request".into())
            .map_err(|e| TransportErrorKind::custom_str(&format!("Failed to get request function: {:?}", e)))?
            .dyn_into::<js_sys::Function>()
            .map_err(|_| TransportErrorKind::custom_str("ethereum.request is not a function"))?;

        let promise = request_fn.call1(&self.ethereum, &request_obj)
            .map_err(|e| TransportErrorKind::custom_str(&format!("Request failed: {:?}", e)))?
            .dyn_into::<js_sys::Promise>()
            .map_err(|_| TransportErrorKind::custom_str("Request did not return a Promise"))?;

        let result = JsFuture::from(promise).await
            .map_err(|e| {
                let err = Eip1193Error::from_js_value(e);
                TransportErrorKind::custom(err)
            })?;

        let result_json = js_sys::JSON::stringify(&result)
            .map_err(|_| TransportErrorKind::custom_str("Failed to stringify result"))?
            .as_string()
            .ok_or_else(|| TransportErrorKind::custom_str("Failed to convert result to string"))?;

        log::debug!("[{}] EIP-1193 response: {}", id, result_json);

        serde_json::from_str(&result_json)
            .map_err(|e| TransportErrorKind::custom_str(&format!("Failed to deserialize: {}", e)))
    }

    /// Get the underlying ethereum object
    pub fn ethereum(&self) -> &JsValue {
        &self.ethereum
    }

    /// Create an Eip1193Signer from this direct instance
    ///
    /// This allows the same ethereum object to be used for both provider and signer operations.
    /// The signer will request accounts if needed and fetch the current chain ID.
    ///
    /// ## Example
    ///
    /// ```rust,ignore
    /// use alloy_eip1193::{Eip1193Direct, Eip1193Provider};
    ///
    /// // Create direct instance
    /// let direct = Eip1193Direct::from_window()?;
    ///
    /// // Use as provider
    /// let provider = Eip1193Provider::new(direct.clone());
    ///
    /// // Also create signer from same instance
    /// let signer = direct.to_signer().await?;
    /// ```
    pub async fn to_signer(&self) -> Result<crate::Eip1193Signer, Eip1193Error> {
        use alloy::primitives::Address;

        // Request accounts if needed
        let accounts: Vec<Address> = self.call("eth_requestAccounts", ()).await
            .map_err(|e| Eip1193Error::JsError(format!("Failed to request accounts: {:?}", e)))?;

        let address = accounts
            .first()
            .copied()
            .ok_or_else(|| Eip1193Error::JsError("No accounts available".to_string()))?;

        // Get chain ID
        let chain_id_u256: U256 = self.call("eth_chainId", ()).await
            .map_err(|e| Eip1193Error::JsError(format!("Failed to get chain ID: {:?}", e)))?;
        let chain_id = chain_id_u256.to::<u64>();

        Ok(crate::Eip1193Signer::new_with_chain_id(
            self.ethereum.clone(),
            address,
            chain_id,
        ))
    }
}

unsafe impl Send for Eip1193Direct {}
unsafe impl Sync for Eip1193Direct {}

/// EIP-1193 Provider that bypasses Transport entirely
///
/// This provider uses `Eip1193Direct` for wallet operations, avoiding the overhead
/// of JSON-RPC request/response wrapping. It can optionally use a fallback provider
/// for read operations, allowing efficient routing of requests.
///
/// ## Design Philosophy
///
/// - Wallet operations (signing, accounts) go directly through EIP-1193
/// - Read operations can use a fallback HTTP provider for efficiency
/// - No Transport layer overhead for wallet operations
///
/// ## Type Parameters
///
/// - `P`: Optional provider for fallback (e.g., for read operations)
/// - `N`: Network type
///
/// ## Example
///
/// ```rust,ignore
/// use alloy_eip1193::{Eip1193Provider, Eip1193Direct};
/// use alloy::providers::ProviderBuilder;
///
/// // Direct provider (wallet operations only)
/// let direct = Eip1193Direct::from_window()?;
/// let provider = Eip1193Provider::<(), Ethereum>::new(direct);
///
/// // With HTTP fallback for read operations
/// let http = ProviderBuilder::new().on_http(rpc_url);
/// let provider = Eip1193Provider::with_fallback(direct, http);
/// ```
pub struct Eip1193Provider<P = (), N = Ethereum> {
    eip1193: Eip1193Direct,
    /// Optional fallback provider for non-wallet operations
    fallback: Option<P>,
    _phantom: PhantomData<N>,
}

impl<N: Network> Eip1193Provider<(), N> {
    /// Create a pure EIP-1193 provider from an Eip1193Direct instance
    pub fn new(direct: Eip1193Direct) -> Self {
        Self {
            eip1193: direct,
            fallback: None,
            _phantom: PhantomData,
        }
    }

    /// Create from a raw ethereum object
    pub fn from_ethereum(ethereum: JsValue) -> Self {
        Self::new(Eip1193Direct::new(ethereum))
    }

    /// Create from window.ethereum
    pub fn from_window() -> Result<Self, Eip1193Error> {
        Ok(Self::new(Eip1193Direct::from_window()?))
    }
}

impl<P: Provider<N>, N: Network> Eip1193Provider<P, N> {
    /// Create with a fallback provider for non-wallet operations
    pub fn with_fallback(direct: Eip1193Direct, fallback: P) -> Self {
        Self {
            eip1193: direct,
            fallback: Some(fallback),
            _phantom: PhantomData,
        }
    }

    /// Create with a fallback provider from raw ethereum object
    pub fn with_fallback_from_ethereum(ethereum: JsValue, fallback: P) -> Self {
        Self::with_fallback(Eip1193Direct::new(ethereum), fallback)
    }
}

/// Determine if a method should always go to EIP-1193
fn should_use_eip1193(method: &str) -> bool {
    matches!(method,
        "eth_sendTransaction" |
        "eth_sign" |
        "personal_sign" |
        "eth_signTypedData" |
        "eth_signTypedData_v3" |
        "eth_signTypedData_v4" |
        "eth_accounts" |
        "eth_requestAccounts" |
        "wallet_switchEthereumChain" |
        "wallet_addEthereumChain" |
        "wallet_watchAsset" |
        "wallet_requestPermissions" |
        "wallet_getPermissions"
    )
}

#[cfg_attr(target_family = "wasm", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_family = "wasm"), async_trait::async_trait)]
impl<P, N> Provider<N> for Eip1193Provider<P, N>
where
    P: Provider<N>,
    N: Network,
{
    fn root(&self) -> &RootProvider<N> {
        // We don't have a root provider - we ARE the provider
        // This is a limitation but acceptable for our use case
        if let Some(fallback) = &self.fallback {
            fallback.root()
        } else {
            panic!("Eip1193Provider used without fallback - root() not available")
        }
    }

    fn client(&self) -> ClientRef<'_> {
        // We don't use RpcClient at all
        if let Some(fallback) = &self.fallback {
            fallback.client()
        } else {
            panic!("Eip1193Provider used without fallback - client() not available")
        }
    }

    fn weak_client(&self) -> WeakClient {
        if let Some(fallback) = &self.fallback {
            fallback.weak_client()
        } else {
            panic!("Eip1193Provider used without fallback - weak_client() not available")
        }
    }

    /// Override to route through EIP-1193 directly
    async fn send_transaction_internal(
        &self,
        tx: SendableTx<N>,
    ) -> TransportResult<PendingTransactionBuilder<N>> {
        match tx {
            SendableTx::Builder(mut tx_request) => {
                // Always use EIP-1193 for unsigned transactions
                TransactionBuilder::prep_for_submission(&mut tx_request);
                let tx_hash: TxHash = self.eip1193
                    .call("eth_sendTransaction", vec![tx_request])
                    .await?;

                // Create pending transaction
                if let Some(fallback) = &self.fallback {
                    Ok(PendingTransactionBuilder::new(fallback.root().clone(), tx_hash))
                } else {
                    // This is a limitation - we need a root provider for PendingTransactionBuilder
                    Err(TransportErrorKind::custom_str("Cannot create PendingTransactionBuilder without fallback provider"))
                }
            }
            SendableTx::Envelope(envelope) => {
                // Signed transaction - can use fallback if available
                if let Some(fallback) = &self.fallback {
                    fallback.send_transaction_internal(SendableTx::Envelope(envelope)).await
                } else {
                    // Send through EIP-1193
                    let raw_tx = envelope.encoded_2718();
                    let tx_hash: TxHash = self.eip1193
                        .call("eth_sendRawTransaction", vec![raw_tx])
                        .await?;
                    Err(TransportErrorKind::custom_str("Cannot create PendingTransactionBuilder without fallback provider"))
                }
            }
        }
    }
}

impl<P, N: Network> Eip1193Provider<P, N> {
    /// Direct access to EIP-1193
    pub fn direct(&self) -> &Eip1193Direct {
        &self.eip1193
    }

    /// Check if fallback provider is available
    pub fn has_fallback(&self) -> bool {
        self.fallback.is_some()
    }

    /// Access fallback provider if available
    pub fn fallback(&self) -> Option<&P> {
        self.fallback.as_ref()
    }

    /// Get the underlying ethereum object (for use with signer)
    pub fn ethereum(&self) -> &JsValue {
        &self.eip1193.ethereum
    }
}

// Direct methods that don't go through Provider trait
impl<P, N: Network> Eip1193Provider<P, N>
where
    P: Provider<N>,
{
    /// Get block number with smart routing
    pub async fn get_block_number(&self) -> TransportResult<u64> {
        if let Some(fallback) = &self.fallback {
            // Use fallback for read operations
            fallback.get_block_number().await
        } else {
            // Use EIP-1193
            self.eip1193.call("eth_blockNumber", ()).await
        }
    }

    /// Get balance with smart routing
    pub async fn get_balance(&self, address: Address) -> TransportResult<alloy::primitives::U256> {
        if let Some(fallback) = &self.fallback {
            fallback.get_balance(address).await
        } else {
            self.eip1193.call("eth_getBalance", (address, "latest")).await
        }
    }

    /// Get chain ID - always from EIP-1193 for accuracy
    pub async fn get_chain_id(&self) -> TransportResult<u64> {
        let chain_id: alloy::primitives::U256 = self.eip1193.call("eth_chainId", ()).await?;
        Ok(chain_id.to::<u64>())
    }
}

unsafe impl<P, N> Send for Eip1193Provider<P, N> {}
unsafe impl<P, N> Sync for Eip1193Provider<P, N> {}