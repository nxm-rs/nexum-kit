//! Leptos application with NexumKit SIWE integration.

use leptos::prelude::*;

#[cfg(feature = "csr")]
use nexum_kit::{
    prelude::*,
    components::modals::{ConnectModal, AccountModal, ChainModal},
    config::{chains, ConnectorGroup},
    theme::{ThemeOptions, BorderRadius, FontStack, OverlayBlur},
    MetaMaskConnector, AuthenticationProvider, AuthenticationStatus,
    HttpSiweBackend, SiweAdapter,
    auth_status, is_authenticated,
};

#[cfg(feature = "csr")]
use std::sync::Arc;

/// Main application component.
#[component]
pub fn App() -> impl IntoView {
    view! {
        <main class="min-h-screen bg-gray-100 dark:bg-gray-900">
            <AppContent />
        </main>
    }
}

/// Application content - only renders on client with hydrate feature.
#[component]
fn AppContent() -> impl IntoView {
    #[cfg(feature = "csr")]
    {
        // Configure NexumKit
        let config = NexumKitConfig::builder()
            .app_name("SIWE Example")
            .chain(chains::mainnet())
            .chain(chains::sepolia())
            .chain(chains::polygon())
            .connector_group(ConnectorGroup::popular(vec![
                Arc::new(MetaMaskConnector::new()),
            ]))
            .build();

        let theme_options = ThemeOptions {
            accent_color: None,
            accent_color_foreground: None,
            border_radius: BorderRadius::Large,
            font_stack: FontStack::Rounded,
            overlay_blur: OverlayBlur::Small,
        };

        // Create SIWE adapter with HTTPS backend pointing to our Axum server
        // Use 127.0.0.1 to match the server address (localhost and 127.0.0.1 are different origins)
        let siwe_backend = HttpSiweBackend::builder()
            .nonce_url("https://127.0.0.1:3001/api/auth/nonce")
            .verify_url("https://127.0.0.1:3001/api/auth/verify")
            .sign_out_url("https://127.0.0.1:3001/api/auth/signout")
            .session_url("https://127.0.0.1:3001/api/auth/me")
            .csrf_url("https://127.0.0.1:3001/api/csrf")
            .build();

        let siwe_adapter = SiweAdapter::builder()
            .domain_str("127.0.0.1")
            .uri_str("https://127.0.0.1:3001")
            .statement("Sign in to SIWE Example")
            .backend(siwe_backend)
            .build();

        // Authentication status signal
        let auth_status_signal = RwSignal::new(AuthenticationStatus::Unauthenticated);

        view! {
            <NexumKitProvider config=config theme=LightTheme theme_options=theme_options>
                <AuthenticationProvider
                    adapter=siwe_adapter
                    status=Signal::from(auth_status_signal)
                    status_writer=auth_status_signal.write_only()
                >
                    <div class="container mx-auto px-4 py-8 max-w-2xl">
                        <Header />
                        <MainContent />
                        <ConnectModal />
                        <AccountModal />
                        <ChainModal />
                    </div>
                </AuthenticationProvider>
            </NexumKitProvider>
        }.into_any()
    }

    #[cfg(not(feature = "csr"))]
    {
        view! {
            <div class="container mx-auto px-4 py-8 max-w-2xl">
                <div class="text-center">
                    <h1 class="text-3xl font-bold text-gray-900 dark:text-white mb-4">
                        "SIWE Example"
                    </h1>
                    <p class="text-gray-600 dark:text-gray-400">
                        "Loading..."
                    </p>
                </div>
            </div>
        }.into_any()
    }
}

/// Header with title and connect button.
#[component]
fn Header() -> impl IntoView {
    #[cfg(feature = "csr")]
    {
        view! {
            <header class="text-center mb-8">
                <h1 class="text-4xl font-bold text-gray-900 dark:text-white mb-2">
                    "Sign-In with Ethereum"
                </h1>
                <p class="text-gray-600 dark:text-gray-400 mb-6">
                    "Production-ready SIWE with Axum backend"
                </p>
                <div class="flex justify-center">
                    <ConnectButton />
                </div>
            </header>
        }.into_any()
    }

    #[cfg(not(feature = "csr"))]
    {
        view! {
            <header class="text-center mb-8">
                <h1 class="text-4xl font-bold text-gray-900 dark:text-white mb-2">
                    "Sign-In with Ethereum"
                </h1>
            </header>
        }.into_any()
    }
}

/// Main content showing authentication status and features.
#[component]
fn MainContent() -> impl IntoView {
    #[cfg(feature = "csr")]
    {
        let auth = auth_status();
        let is_auth = is_authenticated();
        let state = lattice_state();

        view! {
            <div class="space-y-6">
                // Authentication Status Card
                <div class="bg-white dark:bg-gray-800 rounded-xl shadow-lg p-6">
                    <h2 class="text-xl font-semibold text-gray-900 dark:text-white mb-4">
                        "Authentication Status"
                    </h2>

                    <div class="flex items-center gap-4">
                        <div
                            class="px-4 py-2 rounded-lg font-medium"
                            style=move || match auth.get() {
                                AuthenticationStatus::Authenticated => {
                                    "background: rgba(34, 197, 94, 0.2); color: rgb(34, 197, 94);"
                                }
                                AuthenticationStatus::Loading => {
                                    "background: rgba(234, 179, 8, 0.2); color: rgb(234, 179, 8);"
                                }
                                AuthenticationStatus::Unauthenticated => {
                                    "background: rgba(107, 114, 128, 0.2); color: rgb(107, 114, 128);"
                                }
                            }
                        >
                            {move || match auth.get() {
                                AuthenticationStatus::Authenticated => "✓ Authenticated",
                                AuthenticationStatus::Loading => "⏳ Signing in...",
                                AuthenticationStatus::Unauthenticated => "Not signed in",
                            }}
                        </div>

                        <Show when=move || is_auth.get()>
                            <button
                                class="px-4 py-2 rounded-lg font-medium bg-red-100 text-red-600 hover:bg-red-200 transition-colors"
                                on:click=move |_| nexum_kit::sign_out()
                            >
                                "Sign Out"
                            </button>
                        </Show>
                    </div>

                    // Show address when authenticated
                    <Show when=move || is_auth.get()>
                        <div class="mt-4 p-4 bg-gray-50 dark:bg-gray-700 rounded-lg">
                            <p class="text-sm text-gray-500 dark:text-gray-400">
                                "Signed in as:"
                            </p>
                            <p class="font-mono text-sm text-gray-900 dark:text-white break-all">
                                {move || state.address.get().map(|a| format!("{:?}", a)).unwrap_or_default()}
                            </p>
                        </div>
                    </Show>
                </div>

                // How it works
                <div class="bg-white dark:bg-gray-800 rounded-xl shadow-lg p-6">
                    <h2 class="text-xl font-semibold text-gray-900 dark:text-white mb-4">
                        "How It Works"
                    </h2>
                    <ol class="list-decimal list-inside space-y-2 text-gray-700 dark:text-gray-300">
                        <li>"Click 'Connect Wallet' to connect your wallet"</li>
                        <li>"After connecting, you'll be prompted to sign a message"</li>
                        <li>"The signature is verified on the server using alloy-siwe"</li>
                        <li>"A session is created and you're authenticated!"</li>
                    </ol>
                </div>

                // API Endpoints
                <div class="bg-white dark:bg-gray-800 rounded-xl shadow-lg p-6">
                    <h2 class="text-xl font-semibold text-gray-900 dark:text-white mb-4">
                        "API Endpoints"
                    </h2>
                    <div class="space-y-2 font-mono text-sm">
                        <div class="flex gap-2">
                            <span class="px-2 py-1 bg-green-100 text-green-700 rounded">
                                "GET"
                            </span>
                            <span class="text-gray-700 dark:text-gray-300">
                                "/api/auth/nonce"
                            </span>
                        </div>
                        <div class="flex gap-2">
                            <span class="px-2 py-1 bg-blue-100 text-blue-700 rounded">
                                "POST"
                            </span>
                            <span class="text-gray-700 dark:text-gray-300">
                                "/api/auth/verify"
                            </span>
                        </div>
                        <div class="flex gap-2">
                            <span class="px-2 py-1 bg-blue-100 text-blue-700 rounded">
                                "POST"
                            </span>
                            <span class="text-gray-700 dark:text-gray-300">
                                "/api/auth/signout"
                            </span>
                        </div>
                        <div class="flex gap-2">
                            <span class="px-2 py-1 bg-green-100 text-green-700 rounded">
                                "GET"
                            </span>
                            <span class="text-gray-700 dark:text-gray-300">
                                "/api/auth/me"
                            </span>
                        </div>
                    </div>
                </div>
            </div>
        }.into_any()
    }

    #[cfg(not(feature = "csr"))]
    {
        view! {
            <div class="text-center text-gray-600 dark:text-gray-400">
                "Loading application..."
            </div>
        }.into_any()
    }
}
