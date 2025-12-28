//! SIWE adapter implementation.

use alloy::primitives::Bytes;
use alloy_siwe::Message;
use http::uri::Authority;
use iri_string::types::UriString;
use time::OffsetDateTime;

use lattice_core::auth::{AuthenticationAdapter, AuthError, CreateMessageArgs, SiweMessage};

use super::SiweBackend;

/// SIWE authentication adapter using [`alloy_siwe::MessageBuilder`].
pub struct SiweAdapter<B: SiweBackend> {
    domain: Authority,
    uri: UriString,
    statement: Option<String>,
    backend: B,
}

impl<B: SiweBackend> SiweAdapter<B> {
    /// Create a new SIWE adapter.
    pub fn new(
        domain: Authority,
        uri: UriString,
        statement: Option<String>,
        backend: B,
    ) -> Self {
        Self { domain, uri, statement, backend }
    }

    /// Create a builder for configuring the adapter.
    pub fn builder() -> SiweAdapterBuilder<B> {
        SiweAdapterBuilder::default()
    }
}

/// Builder for [`SiweAdapter`].
pub struct SiweAdapterBuilder<B> {
    domain: Option<Authority>,
    uri: Option<UriString>,
    statement: Option<String>,
    backend: Option<B>,
}

impl<B> Default for SiweAdapterBuilder<B> {
    fn default() -> Self {
        Self {
            domain: None,
            uri: None,
            statement: None,
            backend: None,
        }
    }
}

impl<B: SiweBackend> SiweAdapterBuilder<B> {
    /// Set the domain (e.g., "example.com").
    pub fn domain(mut self, domain: Authority) -> Self {
        self.domain = Some(domain);
        self
    }

    /// Set the domain from a string.
    ///
    /// # Panics
    /// Panics if the string is not a valid authority.
    pub fn domain_str(mut self, domain: &str) -> Self {
        self.domain = Some(domain.parse().expect("invalid domain"));
        self
    }

    /// Set the URI (e.g., "https://example.com").
    pub fn uri(mut self, uri: UriString) -> Self {
        self.uri = Some(uri);
        self
    }

    /// Set the URI from a string.
    ///
    /// # Panics
    /// Panics if the string is not a valid URI.
    pub fn uri_str(mut self, uri: &str) -> Self {
        self.uri = Some(uri.parse().expect("invalid URI"));
        self
    }

    /// Set the human-readable statement.
    pub fn statement(mut self, statement: impl Into<String>) -> Self {
        self.statement = Some(statement.into());
        self
    }

    /// Set the backend.
    pub fn backend(mut self, backend: B) -> Self {
        self.backend = Some(backend);
        self
    }

    /// Build the adapter.
    ///
    /// # Panics
    /// Panics if domain, uri, or backend is not set.
    pub fn build(self) -> SiweAdapter<B> {
        SiweAdapter::new(
            self.domain.expect("domain is required"),
            self.uri.expect("uri is required"),
            self.statement,
            self.backend.expect("backend is required"),
        )
    }
}

#[async_trait::async_trait(?Send)]
impl<B: SiweBackend + 'static> AuthenticationAdapter for SiweAdapter<B> {
    async fn get_nonce(&self) -> Result<String, AuthError> {
        self.backend.get_nonce().await
    }

    fn create_message(&self, args: CreateMessageArgs) -> SiweMessage {
        let mut builder = Message::builder()
            .domain(self.domain.clone())
            .address(args.address)
            .uri(self.uri.clone())
            .chain_id(args.chain_id)
            .nonce(args.nonce)
            .issued_at(OffsetDateTime::now_utc().into());

        if let Some(ref statement) = self.statement {
            builder = builder.statement(statement.clone());
        }

        builder.build()
    }

    async fn verify(&self, message: SiweMessage, signature: Bytes) -> Result<bool, AuthError> {
        let message_str = message.to_string();
        let signature_hex = format!("0x{}", alloy::primitives::hex::encode(&signature));
        self.backend.verify(&message_str, &signature_hex).await
    }

    async fn sign_out(&self) -> Result<(), AuthError> {
        self.backend.sign_out().await
    }

    async fn get_session(&self) -> Result<Option<String>, AuthError> {
        self.backend.get_session().await
    }
}
