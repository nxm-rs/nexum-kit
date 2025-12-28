//! SIWE backend trait and HTTP implementation with CSRF protection.

use lattice_core::auth::AuthError;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Request, RequestInit, RequestMode, RequestCredentials, Response, Headers};

/// CSRF token header name
const CSRF_HEADER: &str = "x-csrf-token";

/// Backend for SIWE authentication operations.
///
/// Implement this trait to integrate with your authentication server.
#[async_trait::async_trait(?Send)]
pub trait SiweBackend: Send + Sync {
    /// Fetch a fresh nonce from the server.
    async fn get_nonce(&self) -> Result<String, AuthError>;

    /// Verify a signed SIWE message and create a session.
    ///
    /// # Arguments
    /// * `message` - The SIWE message string (EIP-4361 format)
    /// * `signature` - The hex-encoded signature
    async fn verify(&self, message: &str, signature: &str) -> Result<bool, AuthError>;

    /// Sign out and invalidate the current session.
    async fn sign_out(&self) -> Result<(), AuthError>;

    /// Check if there's an existing authenticated session.
    ///
    /// Returns the authenticated address if there's an active session.
    async fn get_session(&self) -> Result<Option<String>, AuthError>;
}

/// HTTP-based SIWE backend that calls REST endpoints with CSRF protection.
///
/// Uses the browser's `fetch` API with credentials included for cookie support.
/// Automatically fetches and includes CSRF tokens for state-changing requests.
#[derive(Clone)]
pub struct HttpSiweBackend {
    nonce_url: String,
    verify_url: String,
    sign_out_url: String,
    session_url: String,
    csrf_url: Option<String>,
}

impl HttpSiweBackend {
    /// Create a builder for configuring the backend.
    pub fn builder() -> HttpSiweBackendBuilder {
        HttpSiweBackendBuilder::default()
    }

    /// Make a fetch request with credentials included.
    async fn fetch(&self, url: &str, method: &str, body: Option<String>, csrf_token: Option<&str>) -> Result<Response, AuthError> {
        let opts = RequestInit::new();
        opts.set_method(method);
        opts.set_mode(RequestMode::Cors);
        opts.set_credentials(RequestCredentials::Include);

        let headers = Headers::new().map_err(|e| AuthError::Network(format!("{:?}", e)))?;

        if body.is_some() {
            headers.set("Content-Type", "application/json")
                .map_err(|e| AuthError::Network(format!("{:?}", e)))?;
        }

        if let Some(token) = csrf_token {
            headers.set(CSRF_HEADER, token)
                .map_err(|e| AuthError::Network(format!("{:?}", e)))?;
        }

        opts.set_headers(&headers);

        if let Some(body_str) = body {
            opts.set_body(&wasm_bindgen::JsValue::from_str(&body_str));
        }

        let request = Request::new_with_str_and_init(url, &opts)
            .map_err(|e| AuthError::Network(format!("{:?}", e)))?;

        let window = web_sys::window().ok_or_else(|| AuthError::Network("No window".into()))?;
        let resp_value = JsFuture::from(window.fetch_with_request(&request))
            .await
            .map_err(|e| AuthError::Network(format!("{:?}", e)))?;

        resp_value.dyn_into::<Response>()
            .map_err(|e| AuthError::Network(format!("{:?}", e)))
    }

    /// Fetch a CSRF token from the server.
    async fn fetch_csrf_token(&self) -> Result<Option<String>, AuthError> {
        let Some(csrf_url) = &self.csrf_url else {
            return Ok(None);
        };

        let response = self.fetch(csrf_url, "GET", None, None).await?;

        if !response.ok() {
            return Err(AuthError::Network(format!(
                "CSRF token fetch failed with status {}",
                response.status()
            )));
        }

        let text = JsFuture::from(response.text().map_err(|e| AuthError::Network(format!("{:?}", e)))?)
            .await
            .map_err(|e| AuthError::Network(format!("{:?}", e)))?;

        Ok(text.as_string())
    }
}

/// Builder for [`HttpSiweBackend`].
#[derive(Default)]
pub struct HttpSiweBackendBuilder {
    nonce_url: Option<String>,
    verify_url: Option<String>,
    sign_out_url: Option<String>,
    session_url: Option<String>,
    csrf_url: Option<String>,
}

impl HttpSiweBackendBuilder {
    /// Set the nonce endpoint URL.
    pub fn nonce_url(mut self, url: impl Into<String>) -> Self {
        self.nonce_url = Some(url.into());
        self
    }

    /// Set the verify endpoint URL.
    pub fn verify_url(mut self, url: impl Into<String>) -> Self {
        self.verify_url = Some(url.into());
        self
    }

    /// Set the sign-out endpoint URL.
    pub fn sign_out_url(mut self, url: impl Into<String>) -> Self {
        self.sign_out_url = Some(url.into());
        self
    }

    /// Set the session/me endpoint URL.
    pub fn session_url(mut self, url: impl Into<String>) -> Self {
        self.session_url = Some(url.into());
        self
    }

    /// Set the CSRF token endpoint URL (optional).
    ///
    /// If set, CSRF tokens will be fetched and included in state-changing requests.
    pub fn csrf_url(mut self, url: impl Into<String>) -> Self {
        self.csrf_url = Some(url.into());
        self
    }

    /// Build the backend.
    ///
    /// # Panics
    /// Panics if required URLs are not set.
    pub fn build(self) -> HttpSiweBackend {
        HttpSiweBackend {
            nonce_url: self.nonce_url.expect("nonce_url is required"),
            verify_url: self.verify_url.expect("verify_url is required"),
            sign_out_url: self.sign_out_url.expect("sign_out_url is required"),
            session_url: self.session_url.expect("session_url is required"),
            csrf_url: self.csrf_url,
        }
    }
}

#[async_trait::async_trait(?Send)]
impl SiweBackend for HttpSiweBackend {
    async fn get_nonce(&self) -> Result<String, AuthError> {
        #[derive(serde::Deserialize)]
        struct NonceResponse {
            nonce: String,
        }

        let response = self.fetch(&self.nonce_url, "GET", None, None).await?;

        if !response.ok() {
            return Err(AuthError::NonceFetch(format!(
                "Server returned status {}",
                response.status()
            )));
        }

        let text = JsFuture::from(response.text().map_err(|e| AuthError::NonceFetch(format!("{:?}", e)))?)
            .await
            .map_err(|e| AuthError::NonceFetch(format!("{:?}", e)))?;

        let text_str = text.as_string().ok_or_else(|| AuthError::NonceFetch("Invalid response".into()))?;
        let nonce_response: NonceResponse = serde_json::from_str(&text_str)
            .map_err(|e| AuthError::NonceFetch(e.to_string()))?;

        Ok(nonce_response.nonce)
    }

    async fn verify(&self, message: &str, signature: &str) -> Result<bool, AuthError> {
        #[derive(serde::Serialize)]
        struct VerifyRequest<'a> {
            message: &'a str,
            signature: &'a str,
        }

        // Fetch CSRF token for state-changing request
        let csrf_token = self.fetch_csrf_token().await?;

        let body = serde_json::to_string(&VerifyRequest { message, signature })
            .map_err(|e| AuthError::Verification(e.to_string()))?;

        let response = self.fetch(&self.verify_url, "POST", Some(body), csrf_token.as_deref()).await?;

        if response.ok() {
            Ok(true)
        } else if response.status() == 401 {
            Ok(false)
        } else if response.status() == 403 {
            Err(AuthError::Verification("CSRF validation failed".to_string()))
        } else {
            Err(AuthError::Verification(format!(
                "Server returned status {}",
                response.status()
            )))
        }
    }

    async fn sign_out(&self) -> Result<(), AuthError> {
        // Fetch CSRF token for state-changing request
        let csrf_token = self.fetch_csrf_token().await?;

        let response = self.fetch(&self.sign_out_url, "POST", None, csrf_token.as_deref()).await?;

        if response.ok() {
            Ok(())
        } else if response.status() == 403 {
            Err(AuthError::SignOut("CSRF validation failed".to_string()))
        } else {
            Err(AuthError::SignOut(format!(
                "Server returned status {}",
                response.status()
            )))
        }
    }

    async fn get_session(&self) -> Result<Option<String>, AuthError> {
        #[derive(serde::Deserialize)]
        struct MeResponse {
            authenticated: bool,
            address: Option<String>,
        }

        let response = self.fetch(&self.session_url, "GET", None, None).await?;

        if !response.ok() {
            // 401 means not authenticated, which is fine
            if response.status() == 401 {
                return Ok(None);
            }
            return Err(AuthError::Network(format!(
                "Server returned status {}",
                response.status()
            )));
        }

        let text = JsFuture::from(response.text().map_err(|e| AuthError::Network(format!("{:?}", e)))?)
            .await
            .map_err(|e| AuthError::Network(format!("{:?}", e)))?;

        let text_str = text.as_string().ok_or_else(|| AuthError::Network("Invalid response".into()))?;
        let me_response: MeResponse = serde_json::from_str(&text_str)
            .map_err(|e| AuthError::Network(e.to_string()))?;

        if me_response.authenticated {
            Ok(me_response.address)
        } else {
            Ok(None)
        }
    }
}
