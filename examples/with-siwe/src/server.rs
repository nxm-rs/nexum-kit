//! Server-side SIWE authentication handlers with CSRF protection.

use std::time::{SystemTime, UNIX_EPOCH};

use axum::{
    extract::{FromRef, State},
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use tower_sessions::Session;

use crate::auth::{MeResponse, NonceResponse, VerifyRequest, VerifyResponse};

/// CSRF token header name
const CSRF_HEADER: &str = "x-csrf-token";

/// CSRF token session key (must match main.rs)
const CSRF_TOKEN_KEY: &str = "csrf_token";

/// Nonce expiration time in seconds (5 minutes).
const NONCE_EXPIRY_SECS: u64 = 300;

/// Maximum age for issued_at timestamp in seconds (5 minutes).
const MAX_ISSUED_AT_AGE_SECS: u64 = 300;

/// Session validity in seconds (7 days).
///
/// For browser-based apps, a single long-lived session with sliding expiry
/// is simpler and more appropriate than access+refresh token patterns.
/// The session is automatically extended on each authenticated request.
const SESSION_EXPIRY_SECS: u64 = 7 * 24 * 3600;

/// Session keys for storing auth state.
mod session_keys {
    pub const NONCE: &str = "siwe_nonce";
    pub const ADDRESS: &str = "siwe_address";
    pub const AUTHENTICATED_AT: &str = "siwe_authenticated_at";
}

/// Stored nonce with timestamp for expiration checking.
#[derive(Serialize, Deserialize)]
struct StoredNonce {
    value: String,
    created_at: u64,
}

/// SIWE-specific state for auth handlers.
#[derive(Clone)]
pub struct SiweState {
    pub domain: String,
}

/// Validate CSRF token from request header against session.
async fn validate_csrf(session: &Session, headers: &HeaderMap) -> Result<(), (StatusCode, &'static str)> {
    // Get token from header
    let header_token = headers
        .get(CSRF_HEADER)
        .and_then(|v| v.to_str().ok())
        .ok_or((StatusCode::FORBIDDEN, "Missing CSRF token"))?;

    // Get token from session
    let session_token: Option<String> = session
        .get(CSRF_TOKEN_KEY)
        .await
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Session error"))?;

    let session_token = session_token
        .ok_or((StatusCode::FORBIDDEN, "No CSRF token in session"))?;

    // Compare tokens (constant-time comparison would be ideal, but for demo purposes...)
    if header_token != session_token {
        tracing::warn!("CSRF token mismatch");
        return Err((StatusCode::FORBIDDEN, "Invalid CSRF token"));
    }

    Ok(())
}

/// Create the auth API router.
///
/// This router is designed to be nested into a parent router that provides
/// state implementing `FromRef<SiweState>`.
pub fn auth_router<S>() -> Router<S>
where
    S: Clone + Send + Sync + 'static,
    SiweState: FromRef<S>,
{
    Router::new()
        .route("/nonce", get(nonce_handler))
        .route("/verify", post(verify_handler::<S>))
        .route("/signout", post(signout_handler))
        .route("/me", get(me_handler))
}

/// Generate a fresh nonce and store it in the session.
async fn nonce_handler(session: Session) -> impl IntoResponse {
    let nonce = alloy_siwe::generate_nonce();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();

    let stored = StoredNonce {
        value: nonce.clone(),
        created_at: now,
    };

    // Store nonce with timestamp in session for later verification
    if let Err(e) = session.insert(session_keys::NONCE, &stored).await {
        tracing::error!("Failed to store nonce in session: {}", e);
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(NonceResponse { nonce: String::new() }),
        );
    }

    tracing::debug!(nonce = %nonce, "Generated new SIWE nonce");
    (StatusCode::OK, Json(NonceResponse { nonce }))
}

/// Verify a signed SIWE message and create a session.
async fn verify_handler<S>(
    State(state): State<SiweState>,
    headers: HeaderMap,
    session: Session,
    Json(req): Json<VerifyRequest>,
) -> impl IntoResponse
where
    S: Clone + Send + Sync + 'static,
    SiweState: FromRef<S>,
{
    // Validate CSRF token
    if let Err((status, msg)) = validate_csrf(&session, &headers).await {
        return (
            status,
            Json(VerifyResponse {
                success: false,
                address: None,
                error: Some(msg.to_string()),
            }),
        );
    }

    // Get the stored nonce with timestamp
    let stored_nonce: Option<StoredNonce> = match session.get(session_keys::NONCE).await {
        Ok(nonce) => nonce,
        Err(e) => {
            tracing::error!("Failed to get nonce from session: {}", e);
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(VerifyResponse {
                    success: false,
                    address: None,
                    error: Some("Session error".to_string()),
                }),
            );
        }
    };

    let Some(stored_nonce) = stored_nonce else {
        tracing::warn!("No nonce found in session");
        return (
            StatusCode::BAD_REQUEST,
            Json(VerifyResponse {
                success: false,
                address: None,
                error: Some("No nonce found. Please request a new nonce.".to_string()),
            }),
        );
    };

    // Check nonce expiration
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();

    if now - stored_nonce.created_at > NONCE_EXPIRY_SECS {
        tracing::warn!("Nonce expired");
        // Clear the expired nonce
        let _ = session.remove::<StoredNonce>(session_keys::NONCE).await;
        return (
            StatusCode::BAD_REQUEST,
            Json(VerifyResponse {
                success: false,
                address: None,
                error: Some("Nonce expired. Please request a new nonce.".to_string()),
            }),
        );
    }

    // Parse the SIWE message
    let message: alloy_siwe::Message = match req.message.parse() {
        Ok(msg) => msg,
        Err(e) => {
            tracing::warn!("Failed to parse SIWE message: {}", e);
            return (
                StatusCode::BAD_REQUEST,
                Json(VerifyResponse {
                    success: false,
                    address: None,
                    error: Some(format!("Invalid message format: {}", e)),
                }),
            );
        }
    };

    // Verify the nonce matches
    if message.nonce != stored_nonce.value {
        tracing::warn!(
            expected = %stored_nonce.value,
            got = %message.nonce,
            "Nonce mismatch"
        );
        return (
            StatusCode::BAD_REQUEST,
            Json(VerifyResponse {
                success: false,
                address: None,
                error: Some("Nonce mismatch".to_string()),
            }),
        );
    }

    // Validate issued_at timestamp (not too old, not in future)
    let issued_at_secs = message.issued_at.as_ref().unix_timestamp() as u64;

    // Check if issued_at is in the future (allow 1 minute clock skew)
    if issued_at_secs > now + 60 {
        tracing::warn!("Message issued_at is in the future");
        return (
            StatusCode::BAD_REQUEST,
            Json(VerifyResponse {
                success: false,
                address: None,
                error: Some("Message timestamp is in the future".to_string()),
            }),
        );
    }

    // Check if issued_at is too old
    if now - issued_at_secs > MAX_ISSUED_AT_AGE_SECS {
        tracing::warn!("Message issued_at is too old");
        return (
            StatusCode::BAD_REQUEST,
            Json(VerifyResponse {
                success: false,
                address: None,
                error: Some("Message timestamp is too old".to_string()),
            }),
        );
    }

    // Verify the domain matches
    if message.domain.to_string() != state.domain {
        tracing::warn!(
            expected = %state.domain,
            got = %message.domain,
            "Domain mismatch"
        );
        return (
            StatusCode::BAD_REQUEST,
            Json(VerifyResponse {
                success: false,
                address: None,
                error: Some("Domain mismatch".to_string()),
            }),
        );
    }

    // Parse and verify the signature
    let signature = match req.signature.parse::<alloy::primitives::Signature>() {
        Ok(sig) => sig,
        Err(e) => {
            tracing::warn!("Failed to parse signature: {}", e);
            return (
                StatusCode::BAD_REQUEST,
                Json(VerifyResponse {
                    success: false,
                    address: None,
                    error: Some(format!("Invalid signature format: {}", e)),
                }),
            );
        }
    };

    // Verify the signature (EIP-191 personal sign)
    if let Err(e) = message.verify_eip191(&signature) {
        tracing::warn!("Signature verification failed: {}", e);
        return (
            StatusCode::UNAUTHORIZED,
            Json(VerifyResponse {
                success: false,
                address: None,
                error: Some("Invalid signature".to_string()),
            }),
        );
    }

    let address = format!("{:?}", message.address);
    tracing::info!(address = %address, "SIWE verification successful");

    // Clear the nonce (one-time use)
    let _ = session.remove::<StoredNonce>(session_keys::NONCE).await;

    // Store session data (simple approach: address + timestamp)
    // Session expiry is handled by tower-sessions cookie max_age
    let store_result = async {
        session.insert(session_keys::ADDRESS, &address).await?;
        session.insert(session_keys::AUTHENTICATED_AT, now).await?;
        Ok::<_, tower_sessions::session::Error>(())
    }.await;

    if let Err(e) = store_result {
        tracing::error!("Failed to store session data: {}", e);
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(VerifyResponse {
                success: false,
                address: None,
                error: Some("Failed to create session".to_string()),
            }),
        );
    }

    tracing::info!(
        "Session created for {}, valid for {} days",
        address,
        SESSION_EXPIRY_SECS / 86400
    );

    (
        StatusCode::OK,
        Json(VerifyResponse {
            success: true,
            address: Some(address),
            error: None,
        }),
    )
}

/// Sign out and clear the session.
async fn signout_handler(headers: HeaderMap, session: Session) -> impl IntoResponse {
    // Validate CSRF token
    if let Err((status, _msg)) = validate_csrf(&session, &headers).await {
        return status;
    }

    if let Err(e) = session.flush().await {
        tracing::error!("Failed to flush session: {}", e);
        return StatusCode::INTERNAL_SERVER_ERROR;
    }

    tracing::info!("User signed out");
    StatusCode::OK
}

/// Get current authentication status.
///
/// Session expiry is handled by tower-sessions cookie max_age.
/// If the cookie is present and valid, the session exists.
async fn me_handler(session: Session) -> impl IntoResponse {
    let address: Option<String> = session.get(session_keys::ADDRESS).await.unwrap_or(None);

    Json(MeResponse {
        authenticated: address.is_some(),
        address,
    })
}
