//! SIWE Example Server with HTTPS and CSRF protection
//!
//! Run with: cargo leptos watch
//! Or build with: cargo leptos build --release

#[cfg(feature = "ssr")]
mod ssr {
    use axum::{
        http::StatusCode,
        response::{Html, IntoResponse},
        routing::get,
        Router,
    };
    use axum_macros::FromRef;
    use axum_server::tls_rustls::RustlsConfig;
    use leptos::prelude::*;
    use rustls::crypto::ring::default_provider;
    use tower_http::cors::CorsLayer;
    use tower_http::services::ServeDir;
    use tower_sessions::{Expiry, MemoryStore, Session, SessionManagerLayer};
    use time::Duration;

    use nexum_kit_siwe_example::server::{auth_router, SiweState};

    /// CSRF token session key
    const CSRF_TOKEN_KEY: &str = "csrf_token";

    /// Combined application state
    #[derive(Clone, FromRef)]
    pub struct AppState {
        pub leptos_options: LeptosOptions,
        pub siwe_state: SiweState,
    }

    /// Generate self-signed TLS certificate for development
    async fn generate_self_signed_cert() -> RustlsConfig {
        use rcgen::{CertificateParams, KeyPair};

        // Generate a new key pair
        let key_pair = KeyPair::generate().expect("Failed to generate key pair");

        // Create certificate parameters
        let mut params = CertificateParams::default();
        params.subject_alt_names = vec![
            rcgen::SanType::DnsName("localhost".try_into().unwrap()),
            rcgen::SanType::IpAddress(std::net::IpAddr::V4(std::net::Ipv4Addr::new(127, 0, 0, 1))),
        ];

        // Generate self-signed certificate
        let cert = params.self_signed(&key_pair).expect("Failed to generate certificate");

        // Get PEM-encoded certificate and key
        let cert_pem = cert.pem();
        let key_pem = key_pair.serialize_pem();

        tracing::info!("Generated self-signed TLS certificate for localhost/127.0.0.1");

        // Build rustls config
        RustlsConfig::from_pem(cert_pem.into_bytes(), key_pem.into_bytes())
            .await
            .expect("Failed to create RustlsConfig")
    }

    pub async fn run() {
        // Install the ring crypto provider for rustls
        default_provider()
            .install_default()
            .expect("Failed to install rustls crypto provider");

        // Initialize tracing
        tracing_subscriber::fmt()
            .with_max_level(tracing::Level::DEBUG)
            .with_target(true)
            .init();

        tracing::info!("Starting SIWE example server with HTTPS...");

        // Generate TLS certificate
        let tls_config = generate_self_signed_cert().await;

        // Session store (use Redis or database in production)
        let session_store = MemoryStore::default();
        let session_layer = SessionManagerLayer::new(session_store)
            .with_secure(true) // Require HTTPS
            .with_same_site(tower_sessions::cookie::SameSite::Strict) // Strict for CSRF protection
            .with_expiry(Expiry::OnInactivity(Duration::days(7)));

        // CORS configuration
        // Note: When using credentials, we must specify exact origin and headers (not Any)
        let cors = CorsLayer::new()
            .allow_origin([
                "https://localhost:3001".parse::<http::HeaderValue>().unwrap(),
                "https://127.0.0.1:3001".parse::<http::HeaderValue>().unwrap(),
            ])
            .allow_methods([
                http::Method::GET,
                http::Method::POST,
                http::Method::OPTIONS,
            ])
            .allow_headers([
                http::header::CONTENT_TYPE,
                http::header::ACCEPT,
                // CSRF token header
                http::HeaderName::from_static("x-csrf-token"),
            ])
            .allow_credentials(true);

        // Leptos configuration (for site paths)
        let conf = get_configuration(None).unwrap();
        let leptos_options = conf.leptos_options;
        let addr: std::net::SocketAddr = "127.0.0.1:3001".parse().unwrap();

        // Get the site root - cargo-leptos uses workspace-relative paths
        let workspace_root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent() // examples/
            .and_then(|p| p.parent()) // nexum-kit/
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| std::path::PathBuf::from("."));
        let site_pkg = workspace_root.join("target/site/pkg");
        tracing::info!("Site pkg directory: {:?}", site_pkg);

        // SIWE state
        let siwe_state = SiweState {
            domain: "127.0.0.1".to_string(),
        };

        // Combined state
        let app_state = AppState {
            leptos_options,
            siwe_state: siwe_state.clone(),
        };

        // Build the router
        let app = Router::new()
            // Serve the index HTML at root
            .route("/", get(index_handler))
            // CSRF token endpoint
            .route("/api/csrf", get(csrf_handler))
            // SIWE Auth API routes (with CSRF middleware)
            .nest("/api/auth", auth_router::<AppState>())
            // Serve static files (WASM bundle, CSS, etc.)
            .nest_service("/pkg", ServeDir::new(&site_pkg))
            .with_state(app_state)
            .layer(session_layer)
            .layer(cors);

        tracing::info!("Listening on https://{}", addr);
        tracing::warn!("Using self-signed certificate - browser will show security warning");
        tracing::info!("API endpoints:");
        tracing::info!("  GET  /api/csrf         - Get CSRF token");
        tracing::info!("  GET  /api/auth/nonce   - Get a fresh nonce");
        tracing::info!("  POST /api/auth/verify  - Verify SIWE signature");
        tracing::info!("  POST /api/auth/signout - Sign out");
        tracing::info!("  GET  /api/auth/me      - Get current auth status");

        axum_server::bind_rustls(addr, tls_config)
            .serve(app.into_make_service())
            .await
            .unwrap();
    }

    /// Generate and return a CSRF token
    async fn csrf_handler(session: Session) -> impl IntoResponse {
        // Generate a new CSRF token
        let token = alloy_siwe::generate_nonce();

        // Store in session
        if let Err(e) = session.insert(CSRF_TOKEN_KEY, &token).await {
            tracing::error!("Failed to store CSRF token: {}", e);
            return (StatusCode::INTERNAL_SERVER_ERROR, "").into_response();
        }

        // Return token as plain text
        token.into_response()
    }

    /// Serve the index HTML page
    async fn index_handler() -> Html<String> {
        Html(INDEX_HTML.to_string())
    }

    /// Static HTML for CSR - the app mounts into the body
    const INDEX_HTML: &str = r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="utf-8">
    <meta name="viewport" content="width=device-width, initial-scale=1">
    <title>SIWE Example</title>
    <script src="https://cdn.tailwindcss.com"></script>
    <script type="module">
        console.log('[SIWE] Starting WASM load...');
        import init from '/pkg/nexum-kit-siwe-example.js';
        console.log('[SIWE] JS module loaded, initializing WASM...');
        init('/pkg/nexum-kit-siwe-example.wasm')
            .then(() => console.log('[SIWE] WASM initialized successfully'))
            .catch(e => console.error('[SIWE] WASM init failed:', e));
    </script>
</head>
<body>
    <main class="min-h-screen bg-gray-100 dark:bg-gray-900">
        <div class="container mx-auto px-4 py-8 max-w-2xl">
            <div class="text-center">
                <h1 class="text-3xl font-bold text-gray-900 dark:text-white mb-4">
                    SIWE Example
                </h1>
                <p class="text-gray-600 dark:text-gray-400">
                    Loading...
                </p>
            </div>
        </div>
    </main>
</body>
</html>"#;
}

#[cfg(feature = "ssr")]
#[tokio::main]
async fn main() {
    ssr::run().await;
}

#[cfg(not(feature = "ssr"))]
fn main() {
    // This binary requires SSR feature
    panic!("This binary requires the 'ssr' feature. Run with: cargo leptos watch");
}
