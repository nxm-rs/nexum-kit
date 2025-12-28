//! Authentication support for Sign-In with Ethereum (SIWE).

use std::sync::Arc;

use alloy::signers::Signer;
use leptos::prelude::*;
use wasm_bindgen_futures::spawn_local;

use lattice_core::{
    auth::{AuthenticationAdapter, AuthenticationStatus, CreateMessageArgs},
    ConnectionStatus,
};

use crate::provider::lattice_state;

/// Type alias for the sign-in function stored in context.
type SignInFn = Arc<dyn Fn(WriteSignal<AuthenticationStatus>) + Send + Sync>;

/// Reactive authentication context provided by [`AuthenticationProvider`].
#[derive(Clone)]
pub struct AuthContext {
    /// The authentication status signal (owned by parent component).
    pub status: Signal<AuthenticationStatus>,
    status_writer: WriteSignal<AuthenticationStatus>,
    sign_in_fn: StoredValue<SignInFn>,
    sign_out_fn: StoredValue<Arc<dyn Fn() + Send + Sync>>,
    enabled: bool,
}

impl AuthContext {
    /// Get current authentication status.
    pub fn status(&self) -> AuthenticationStatus {
        self.status.get()
    }

    /// Check if user is authenticated.
    pub fn is_authenticated(&self) -> bool {
        self.status.get() == AuthenticationStatus::Authenticated
    }

    /// Check if authentication is loading.
    pub fn is_loading(&self) -> bool {
        self.status.get() == AuthenticationStatus::Loading
    }

    /// Check if user is unauthenticated.
    pub fn is_unauthenticated(&self) -> bool {
        self.status.get() == AuthenticationStatus::Unauthenticated
    }

    /// Check if authentication is enabled.
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Start the SIWE sign-in flow.
    ///
    /// This will:
    /// 1. Fetch a nonce from the backend
    /// 2. Create a SIWE message
    /// 3. Request the user to sign the message
    /// 4. Verify the signature with the backend
    /// 5. Update status to Authenticated on success
    pub fn sign_in(&self) {
        let status_writer = self.status_writer;
        (self.sign_in_fn.get_value())(status_writer);
    }

    /// Sign out the user via the adapter.
    pub fn sign_out(&self) {
        (self.sign_out_fn.get_value())();
    }
}

/// Provider component that adds authentication context to the tree.
///
/// Handles auto sign-out on wallet disconnect and account change.
#[component]
pub fn AuthenticationProvider<A>(
    /// The authentication adapter.
    adapter: A,
    /// Authentication status signal (owned by parent).
    #[prop(into)]
    status: Signal<AuthenticationStatus>,
    /// Write signal for updating status (from the same RwSignal as status).
    status_writer: WriteSignal<AuthenticationStatus>,
    /// Enable/disable authentication.
    #[prop(default = true)]
    enabled: bool,
    children: Children,
) -> impl IntoView
where
    A: AuthenticationAdapter + 'static,
{
    let adapter_arc = Arc::new(adapter);
    let lattice = lattice_state();

    // Create sign-in closure that performs full SIWE flow
    let adapter_for_signin = adapter_arc.clone();
    let lattice_for_signin = lattice.clone();
    let sign_in_fn: SignInFn = Arc::new(move |status_writer: WriteSignal<AuthenticationStatus>| {
        let adapter = adapter_for_signin.clone();
        let lattice = lattice_for_signin.clone();

        spawn_local(async move {
            // Set loading status
            status_writer.set(AuthenticationStatus::Loading);

            // Get current address and chain
            let address = match lattice.address.get_untracked() {
                Some(addr) => addr,
                None => {
                    tracing::error!(target: "lattice_leptos::auth", "sign_in failed: no address");
                    status_writer.set(AuthenticationStatus::Unauthenticated);
                    return;
                }
            };

            let chain_id = lattice.chain.get_untracked()
                .map(|c| c.id())
                .unwrap_or(1);

            // Get nonce from backend
            let nonce = match adapter.get_nonce().await {
                Ok(n) => n,
                Err(e) => {
                    tracing::error!(target: "lattice_leptos::auth", "get_nonce failed: {}", e);
                    status_writer.set(AuthenticationStatus::Unauthenticated);
                    return;
                }
            };

            // Create SIWE message
            let message = adapter.create_message(CreateMessageArgs {
                nonce,
                address,
                chain_id,
            });

            // Get signer and sign the message
            let signer = match lattice.signer() {
                Some(s) => s,
                None => {
                    tracing::error!(target: "lattice_leptos::auth", "sign_in failed: no signer available");
                    status_writer.set(AuthenticationStatus::Unauthenticated);
                    return;
                }
            };

            let message_str = message.to_string();
            let signature: alloy::primitives::Signature = match signer.sign_message(message_str.as_bytes()).await {
                Ok(sig) => sig,
                Err(e) => {
                    tracing::error!(target: "lattice_leptos::auth", "sign_message failed: {}", e);
                    status_writer.set(AuthenticationStatus::Unauthenticated);
                    return;
                }
            };
            let signature = alloy::primitives::Bytes::from(signature.as_bytes().to_vec());

            // Verify with backend
            match adapter.verify(message, signature).await {
                Ok(true) => {
                    tracing::info!(target: "lattice_leptos::auth", "sign_in successful");
                    status_writer.set(AuthenticationStatus::Authenticated);
                }
                Ok(false) => {
                    tracing::warn!(target: "lattice_leptos::auth", "verification rejected");
                    status_writer.set(AuthenticationStatus::Unauthenticated);
                }
                Err(e) => {
                    tracing::error!(target: "lattice_leptos::auth", "verify failed: {}", e);
                    status_writer.set(AuthenticationStatus::Unauthenticated);
                }
            }
        });
    });

    // Create sign-out closure
    let adapter_for_signout = adapter_arc.clone();
    let status_writer_for_signout = status_writer;
    let sign_out_fn: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
        let adapter = adapter_for_signout.clone();
        let status_writer = status_writer_for_signout;
        spawn_local(async move {
            if let Err(e) = adapter.sign_out().await {
                tracing::error!(target: "lattice_leptos::auth", "sign_out failed: {}", e);
            }
            status_writer.set(AuthenticationStatus::Unauthenticated);
        });
    });

    provide_context(AuthContext {
        status,
        status_writer,
        sign_in_fn: StoredValue::new(sign_in_fn.clone()),
        sign_out_fn: StoredValue::new(sign_out_fn.clone()),
        enabled,
    });

    // Check for existing session on mount
    if enabled {
        let adapter_for_session = adapter_arc.clone();
        let status_writer_for_session = status_writer;
        spawn_local(async move {
            tracing::debug!(target: "lattice_leptos::auth", "checking for existing session");
            match adapter_for_session.get_session().await {
                Ok(Some(address)) => {
                    tracing::info!(target: "lattice_leptos::auth", "restored session for {}", address);
                    status_writer_for_session.set(AuthenticationStatus::Authenticated);
                }
                Ok(None) => {
                    tracing::debug!(target: "lattice_leptos::auth", "no existing session");
                    status_writer_for_session.set(AuthenticationStatus::Unauthenticated);
                }
                Err(e) => {
                    tracing::warn!(target: "lattice_leptos::auth", "session check failed: {}", e);
                    status_writer_for_session.set(AuthenticationStatus::Unauthenticated);
                }
            }
        });
    }

    if enabled {
        let sign_out_for_disconnect = sign_out_fn.clone();

        // Auto sign-out on wallet disconnect
        Effect::new(move |prev_connected: Option<bool>| {
            let is_connected = lattice.status.get() == ConnectionStatus::Connected;
            let auth_status = status.get();

            if prev_connected == Some(true)
                && !is_connected
                && auth_status == AuthenticationStatus::Authenticated
            {
                tracing::info!(target: "lattice_leptos::auth", "wallet disconnected, signing out");
                (sign_out_for_disconnect)();
            }

            is_connected
        });

        // Auto sign-out on account change
        let sign_out_for_account = sign_out_fn;
        let prev_address = StoredValue::new(None::<alloy::primitives::Address>);

        Effect::new(move |_| {
            let current_address = lattice.address.get();
            let auth_status = status.get();
            let previous = prev_address.get_value();

            if let (Some(prev), Some(curr)) = (previous, current_address) {
                if prev != curr && auth_status == AuthenticationStatus::Authenticated {
                    tracing::info!(target: "lattice_leptos::auth", "account changed, signing out");
                    (sign_out_for_account)();
                }
            }

            prev_address.set_value(current_address);
        });
    }

    children()
}

/// Get authentication context. Panics if outside [`AuthenticationProvider`].
pub fn auth_context() -> AuthContext {
    expect_context::<AuthContext>()
}

/// Try to get authentication context.
pub fn try_auth_context() -> Option<AuthContext> {
    use_context::<AuthContext>()
}

/// Get authentication status as a reactive signal.
pub fn auth_status() -> Signal<AuthenticationStatus> {
    expect_context::<AuthContext>().status
}

/// Reactive signal for whether user is authenticated.
pub fn is_authenticated() -> Signal<bool> {
    let status = auth_status();
    Signal::derive(move || status.get() == AuthenticationStatus::Authenticated)
}

/// Reactive signal for whether authentication is loading.
pub fn is_auth_loading() -> Signal<bool> {
    let status = auth_status();
    Signal::derive(move || status.get() == AuthenticationStatus::Loading)
}

/// Reactive signal for whether user is unauthenticated.
pub fn is_unauthenticated() -> Signal<bool> {
    let status = auth_status();
    Signal::derive(move || status.get() == AuthenticationStatus::Unauthenticated)
}

/// Sign out the current user.
pub fn sign_out() {
    auth_context().sign_out();
}

/// Start the SIWE sign-in flow.
pub fn sign_in() {
    auth_context().sign_in();
}
