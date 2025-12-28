use std::sync::Arc;

use leptos::prelude::*;
use leptos::task::spawn_local;
use nexum_kit::prelude::*;
use nexum_kit::components::modals::{ConnectModal, ConnectModalFooter, AccountModal, ChainModal};
use nexum_kit::components::{AccountStatus, ChainStatus, ResponsiveValue};
use nexum_kit::state::modal::use_modal_state;
use nexum_kit::context::{
    ens_name, ens_avatar, ens_address,
    balance, transaction_count, block_number, gas_price,
};
use nexum_kit::QueryStateExt;
use nexum_kit::utils::{format_ens, emoji_avatar_for_address};
use nexum_kit::theme::{LightTheme, DarkTheme, MidnightTheme, ThemeOptions, BorderRadius, FontStack, OverlayBlur};
use nexum_kit::config::{chains, ConnectorGroup};
use nexum_kit::{MetaMaskConnector, AuthenticationProvider, AuthenticationStatus, SiweAdapter, SiweBackend, AuthError, auth_status, is_authenticated};
use alloy::signers::Signer;
use alloy::dyn_abi::eip712::TypedData;
use alloy::primitives::Address;
use alloy::providers::Provider;
use alloy_eip1193::prelude::*;

/// Mock SIWE backend for demo purposes.
/// In a real app, this would call your authentication server.
#[derive(Clone)]
struct MockSiweBackend;

#[async_trait::async_trait(?Send)]
impl SiweBackend for MockSiweBackend {
    async fn get_nonce(&self) -> Result<String, AuthError> {
        // Generate a simple random nonce (in production, this comes from your server)
        // Using timestamp + random bytes for uniqueness
        let timestamp = js_sys::Date::now() as u64;
        let random = js_sys::Math::random();
        Ok(format!("{:x}{:x}", timestamp, (random * 1e16) as u64))
    }

    async fn verify(&self, message: &str, signature: &str) -> Result<bool, AuthError> {
        // In a real app, the server would verify the signature
        // For demo, we just log and accept
        tracing::info!(target: "mock_siwe", "Verifying SIWE message");
        tracing::debug!(target: "mock_siwe", message = %message, signature = %signature);

        // Simulate server verification delay
        gloo_timers::future::sleep(std::time::Duration::from_millis(500)).await;

        Ok(true)
    }

    async fn sign_out(&self) -> Result<(), AuthError> {
        tracing::info!(target: "mock_siwe", "Signed out");
        Ok(())
    }

    async fn get_session(&self) -> Result<Option<String>, AuthError> {
        // Mock backend has no persistent session
        Ok(None)
    }
}

const LOG_LEVEL_STORAGE_KEY: &str = "nexum_kit_log_level";

/// Get the log level from localStorage, defaulting to INFO
fn get_stored_log_level() -> tracing::Level {
    let window: Option<web_sys::Window> = web_sys::window();
    let storage: Option<web_sys::Storage> = window
        .and_then(|w| w.local_storage().ok().flatten());
    let level_str: Option<String> = storage
        .and_then(|s| s.get_item(LOG_LEVEL_STORAGE_KEY).ok().flatten());

    level_str
        .and_then(|level| match level.to_lowercase().as_str() {
            "trace" => Some(tracing::Level::TRACE),
            "debug" => Some(tracing::Level::DEBUG),
            "info" => Some(tracing::Level::INFO),
            "warn" => Some(tracing::Level::WARN),
            "error" => Some(tracing::Level::ERROR),
            _ => None,
        })
        .unwrap_or(tracing::Level::INFO)
}

fn main() {
    console_error_panic_hook::set_once();

    // Get log level from localStorage (persisted across reloads)
    let log_level = get_stored_log_level();

    // Initialize wasm-tracing with proper browser console colors
    let config = wasm_tracing::WASMLayerConfigBuilder::new()
        .set_max_level(log_level)
        .set_console_config(wasm_tracing::ConsoleConfig::ReportWithConsoleColor)
        .build();
    wasm_tracing::set_as_global_default_with_config(config);

    // Log the current level so users know what's active
    tracing::info!(level = %log_level, "tracing initialized (change with localStorage.setItem('{}', 'debug'))", LOG_LEVEL_STORAGE_KEY);

    mount_to_body(|| {
        view! {
            <App />
        }
    })
}

#[derive(Clone, Copy, PartialEq)]
enum ThemeMode {
    Light,
    Dark,
    Midnight,
}

impl ThemeMode {
    fn next(&self) -> Self {
        match self {
            Self::Light => Self::Dark,
            Self::Dark => Self::Midnight,
            Self::Midnight => Self::Light,
        }
    }

    fn name(&self) -> &'static str {
        match self {
            Self::Light => "Light",
            Self::Dark => "Dark",
            Self::Midnight => "Midnight",
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum LogLevel {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
}

impl LogLevel {
    fn all() -> &'static [LogLevel] {
        &[LogLevel::Trace, LogLevel::Debug, LogLevel::Info, LogLevel::Warn, LogLevel::Error]
    }

    fn name(&self) -> &'static str {
        match self {
            Self::Trace => "trace",
            Self::Debug => "debug",
            Self::Info => "info",
            Self::Warn => "warn",
            Self::Error => "error",
        }
    }

    fn from_str(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "trace" => Some(Self::Trace),
            "debug" => Some(Self::Debug),
            "info" => Some(Self::Info),
            "warn" => Some(Self::Warn),
            "error" => Some(Self::Error),
            _ => None,
        }
    }
}

/// Save log level to localStorage and reload the page
fn set_log_level(level: LogLevel) {
    if let Some(window) = web_sys::window() {
        if let Ok(Some(storage)) = window.local_storage() {
            let _ = storage.set_item(LOG_LEVEL_STORAGE_KEY, level.name());
            tracing::info!(level = level.name(), "log level changed, reloading...");
            let _ = window.location().reload();
        }
    }
}

/// Get current log level from localStorage
fn current_log_level() -> LogLevel {
    let window: Option<web_sys::Window> = web_sys::window();
    let storage: Option<web_sys::Storage> = window
        .and_then(|w| w.local_storage().ok().flatten());
    let level_str: Option<String> = storage
        .and_then(|s| s.get_item(LOG_LEVEL_STORAGE_KEY).ok().flatten());

    level_str
        .and_then(|s| LogLevel::from_str(&s))
        .unwrap_or(LogLevel::Info)
}

/// Get native currency symbol for a chain
fn native_symbol(chain: Option<nexum_kit::Chain>) -> &'static str {
    match chain.map(|c: nexum_kit::Chain| c.id()) {
        Some(1) => "ETH",      // Mainnet
        Some(11155111) => "ETH", // Sepolia
        Some(137) => "MATIC",  // Polygon
        Some(42161) => "ETH",  // Arbitrum
        Some(10) => "ETH",     // Optimism
        Some(100) => "xDAI",   // Gnosis
        Some(56) => "BNB",     // BSC
        Some(43114) => "AVAX", // Avalanche
        _ => "ETH",
    }
}

#[component]
fn App() -> impl IntoView {
    let (theme_mode, set_theme_mode) = signal(ThemeMode::Light);

    // Reactive color signals derived from theme mode
    let bg_color = Signal::derive(move || match theme_mode.get() {
        ThemeMode::Light => "#f5f5f5",
        ThemeMode::Dark => "#1A1B1F",
        ThemeMode::Midnight => "#000",
    });

    let text_color = Signal::derive(move || match theme_mode.get() {
        ThemeMode::Light => "#25292E",
        ThemeMode::Dark => "#FFF",
        ThemeMode::Midnight => "#FFF",
    });

    let card_bg = Signal::derive(move || match theme_mode.get() {
        ThemeMode::Light => "#FFF",
        ThemeMode::Dark => "#1A1B1F",
        ThemeMode::Midnight => "#000",
    });

    // Configure chains (using default public RPC URLs)
    let config = NexumKitConfig::builder()
        .app_name("NexumKit Demo")
        .chain(chains::mainnet())
        .chain(chains::sepolia())
        .chain(chains::polygon())
        .chain(chains::arbitrum())
        .chain(chains::optimism())
        .chain(chains::gnosis())
        // Configure connectors for auto-reconnect support
        .connector_group(ConnectorGroup::popular(vec![
            Arc::new(MetaMaskConnector::new()),
        ]))
        .build();

    // Create theme options with blur enabled
    let theme_options = ThemeOptions {
        accent_color: None,
        accent_color_foreground: None,
        border_radius: BorderRadius::Large,
        font_stack: FontStack::Rounded,
        overlay_blur: OverlayBlur::Small, // Enable blur on modal backdrop
    };

    // Create SIWE adapter with mock backend
    let siwe_adapter = SiweAdapter::builder()
        .domain_str("localhost")
        .uri_str("http://localhost:3000")
        .statement("Sign in to NexumKit Demo")
        .backend(MockSiweBackend)
        .build();

    // Authentication status signal (owned by App, shared with AuthenticationProvider)
    let auth_status_signal = RwSignal::new(AuthenticationStatus::Unauthenticated);

    view! {
        <NexumKitProvider config=config theme=LightTheme theme_options=theme_options>
            <AuthenticationProvider
                adapter=siwe_adapter
                status=Signal::from(auth_status_signal)
                status_writer=auth_status_signal.write_only()
            >
                <AppContent
                    theme_mode=theme_mode
                    set_theme_mode=set_theme_mode
                    bg_color=bg_color
                    text_color=text_color
                    card_bg=card_bg
                />
            </AuthenticationProvider>
        </NexumKitProvider>
    }
}

#[component]
fn AppContent(
    theme_mode: ReadSignal<ThemeMode>,
    set_theme_mode: WriteSignal<ThemeMode>,
    bg_color: Signal<&'static str>,
    text_color: Signal<&'static str>,
    card_bg: Signal<&'static str>,
) -> impl IntoView {
    // Get theme context for reactive theme switching
    let theme_ctx = theme();

    // Toggle for showing ConnectModal footer
    let (show_footer, set_show_footer) = signal(true);

    // Handle theme toggle - updates both theme mode signal and actual theme
    let handle_theme_toggle = move |_: leptos::ev::MouseEvent| {
        let next_mode = theme_mode.get().next();
        set_theme_mode.set(next_mode);

        // Update the actual NexumKit theme
        match next_mode {
            ThemeMode::Light => theme_ctx.set_theme(&LightTheme),
            ThemeMode::Dark => theme_ctx.set_theme(&DarkTheme),
            ThemeMode::Midnight => theme_ctx.set_theme(&MidnightTheme),
        }
    };

    view! {
        <div
            class="min-h-screen flex flex-col items-center justify-center gap-6 p-4"
            style=move || format!("background: {}; transition: background 0.3s ease;", bg_color.get())
        >
            <div class="text-center space-y-2">
                <h1
                    class="text-5xl font-bold"
                    style=move || format!(
                        "color: {}; transition: color 0.3s ease;",
                        text_color.get()
                    )
                >
                    "Nexum-Kit"
                </h1>
                <p
                    class="text-lg"
                    style=move || format!("color: {}; opacity: 0.8;", text_color.get())
                >
                    "Lattice Architecture Complete"
                </p>
            </div>

            <div
                class="rounded-2xl p-8 shadow-lg max-w-md w-full space-y-4"
                style=move || format!(
                    "background: {}; transition: background 0.3s ease;",
                    card_bg.get()
                )
            >
                <div class="flex justify-between items-center mb-4">
                    <h2
                        class="text-2xl font-bold"
                        style=move || format!("color: {};", text_color.get())
                    >
                        "Features Implemented"
                    </h2>
                    <div class="flex gap-2 items-center">
                        // Log level selector
                        <select
                            class="px-2 py-1 rounded-lg text-sm font-medium border-none cursor-pointer"
                            style="background: var(--nk-colors-menuItemBackground); color: var(--nk-colors-modalText);"
                            on:change=move |ev| {
                                let value = event_target_value(&ev);
                                if let Some(level) = LogLevel::from_str(&value) {
                                    set_log_level(level);
                                }
                            }
                        >
                            {LogLevel::all().iter().map(|level| {
                                let is_current = current_log_level() == *level;
                                view! {
                                    <option
                                        value=level.name()
                                        selected=is_current
                                    >
                                        {format!("Log: {}", level.name())}
                                    </option>
                                }
                            }).collect_view()}
                        </select>
                        <button
                            class="px-3 py-1 rounded-lg text-sm font-medium"
                            style="background: var(--nk-colors-accentColor); color: var(--nk-colors-accentColorForeground);"
                            on:click=handle_theme_toggle
                        >
                            {move || format!("Theme: {}", theme_mode.get().name())}
                        </button>
                    </div>
                </div>

                // Footer toggle
                <div class="flex items-center gap-2 mb-2">
                    <label
                        class="text-sm flex items-center gap-2 cursor-pointer"
                        style=move || format!("color: {};", text_color.get())
                    >
                        <input
                            type="checkbox"
                            checked=move || show_footer.get()
                            on:change=move |_| set_show_footer.update(|v| *v = !*v)
                            class="w-4 h-4"
                        />
                        "Show modal footer"
                    </label>
                </div>
                <ul
                    class="space-y-2"
                    style=move || format!("color: {}; opacity: 0.8;", text_color.get())
                >
                    <li>"✅ lattice-core: Framework-agnostic state"</li>
                    <li>"✅ lattice-leptos: Reactive signals & context"</li>
                    <li>"✅ lattice-query: Stale-while-revalidate cache"</li>
                    <li>"✅ ENS resolution (name, avatar, address)"</li>
                    <li>"✅ Auto-reconnect on page reload"</li>
                    <li>"✅ Light, Dark & Midnight themes"</li>
                    <li>"✅ SIWE Authentication (Sign-In with Ethereum)"</li>
                </ul>

                // Authentication status indicator
                <AuthStatusBadge text_color=text_color />

                <div class="pt-4">
                    <ConnectButton />
                </div>

                // ConnectButton Permutations Section
                <ConnectButtonPermutations text_color=text_color />

                // ConnectModal with optional footer based on toggle
                {move || {
                    if show_footer.get() {
                        view! { <ConnectModal footer=ConnectModalFooter::default() /> }.into_any()
                    } else {
                        view! { <ConnectModal /> }.into_any()
                    }
                }}
                <AccountModal />
                <ChainModal />

                <p
                    class="text-sm pt-2"
                    style=move || format!("color: {}; opacity: 0.6;", text_color.get())
                >
                    "Click the button to see the modal! 🎉"
                </p>
            </div>

            // Demo section - only shows when connected
            <DemoSection
                card_bg=card_bg
                text_color=text_color
            />

            // ENS Demo section - always visible
            <EnsDemo
                card_bg=card_bg
                text_color=text_color
            />
        </div>
    }
}

/// Interactive ConnectButton props editor
#[component]
fn ConnectButtonPermutations(
    text_color: Signal<&'static str>,
) -> impl IntoView {
    // Signals for each prop
    let (label, set_label) = signal("Connect Wallet".to_string());
    let (account_status, set_account_status) = signal(AccountStatus::Full);
    let (chain_status, set_chain_status) = signal(ChainStatus::Full);
    let (show_balance, set_show_balance) = signal(true);

    // Helper to create radio button style
    let radio_style = move |selected: bool| {
        if selected {
            "background: var(--nk-colors-accentColor); color: var(--nk-colors-accentColorForeground);"
        } else {
            "background: rgba(128,128,128,0.2); color: inherit;"
        }
    };

    view! {
        <div class="pt-6 space-y-6">
            <h3
                class="text-xl font-bold"
                style=move || format!("color: {};", text_color.get())
            >
                "ConnectButton Props Editor"
            </h3>
            <p
                class="text-sm opacity-70"
                style=move || format!("color: {};", text_color.get())
            >
                "Adjust props below and see changes instantly"
            </p>

            // Preview area
            <div class="p-6 rounded-xl flex items-center justify-center" style="background: rgba(0,0,0,0.1); min-height: 80px;">
                {move || {
                    let l = label.get();
                    let a = account_status.get();
                    let c = chain_status.get();
                    let b = show_balance.get();
                    view! {
                        <ConnectButton
                            label=l
                            account_status=ResponsiveValue::new(a)
                            chain_status=ResponsiveValue::new(c)
                            show_balance=ResponsiveValue::new(b)
                        />
                    }
                }}
            </div>

            // Props controls
            <div class="space-y-4">
                // Label input
                <div class="space-y-2">
                    <label
                        class="text-sm font-semibold block"
                        style=move || format!("color: {}; opacity: 0.8;", text_color.get())
                    >
                        "label"
                    </label>
                    <input
                        type="text"
                        class="w-full px-3 py-2 rounded-lg text-sm"
                        style="background: rgba(0,0,0,0.1); border: 1px solid rgba(128,128,128,0.3); color: inherit;"
                        prop:value=move || label.get()
                        on:input=move |ev| set_label.set(event_target_value(&ev))
                    />
                </div>

                // Account Status selector
                <div class="space-y-2">
                    <label
                        class="text-sm font-semibold block"
                        style=move || format!("color: {}; opacity: 0.8;", text_color.get())
                    >
                        "accountStatus"
                    </label>
                    <div class="flex flex-wrap gap-2">
                        <button
                            class="px-3 py-1.5 rounded-lg text-sm font-medium transition-all"
                            style=move || radio_style(account_status.get() == AccountStatus::Full)
                            on:click=move |_| set_account_status.set(AccountStatus::Full)
                        >
                            "Full"
                        </button>
                        <button
                            class="px-3 py-1.5 rounded-lg text-sm font-medium transition-all"
                            style=move || radio_style(account_status.get() == AccountStatus::Avatar)
                            on:click=move |_| set_account_status.set(AccountStatus::Avatar)
                        >
                            "Avatar"
                        </button>
                        <button
                            class="px-3 py-1.5 rounded-lg text-sm font-medium transition-all"
                            style=move || radio_style(account_status.get() == AccountStatus::Address)
                            on:click=move |_| set_account_status.set(AccountStatus::Address)
                        >
                            "Address"
                        </button>
                    </div>
                </div>

                // Chain Status selector
                <div class="space-y-2">
                    <label
                        class="text-sm font-semibold block"
                        style=move || format!("color: {}; opacity: 0.8;", text_color.get())
                    >
                        "chainStatus"
                    </label>
                    <div class="flex flex-wrap gap-2">
                        <button
                            class="px-3 py-1.5 rounded-lg text-sm font-medium transition-all"
                            style=move || radio_style(chain_status.get() == ChainStatus::Full)
                            on:click=move |_| set_chain_status.set(ChainStatus::Full)
                        >
                            "Full"
                        </button>
                        <button
                            class="px-3 py-1.5 rounded-lg text-sm font-medium transition-all"
                            style=move || radio_style(chain_status.get() == ChainStatus::Icon)
                            on:click=move |_| set_chain_status.set(ChainStatus::Icon)
                        >
                            "Icon"
                        </button>
                        <button
                            class="px-3 py-1.5 rounded-lg text-sm font-medium transition-all"
                            style=move || radio_style(chain_status.get() == ChainStatus::Name)
                            on:click=move |_| set_chain_status.set(ChainStatus::Name)
                        >
                            "Name"
                        </button>
                        <button
                            class="px-3 py-1.5 rounded-lg text-sm font-medium transition-all"
                            style=move || radio_style(chain_status.get() == ChainStatus::None)
                            on:click=move |_| set_chain_status.set(ChainStatus::None)
                        >
                            "None"
                        </button>
                    </div>
                </div>

                // Show Balance toggle
                <div class="space-y-2">
                    <label
                        class="text-sm font-semibold block"
                        style=move || format!("color: {}; opacity: 0.8;", text_color.get())
                    >
                        "showBalance"
                    </label>
                    <div class="flex gap-2">
                        <button
                            class="px-3 py-1.5 rounded-lg text-sm font-medium transition-all"
                            style=move || radio_style(show_balance.get())
                            on:click=move |_| set_show_balance.set(true)
                        >
                            "true"
                        </button>
                        <button
                            class="px-3 py-1.5 rounded-lg text-sm font-medium transition-all"
                            style=move || radio_style(!show_balance.get())
                            on:click=move |_| set_show_balance.set(false)
                        >
                            "false"
                        </button>
                    </div>
                </div>
            </div>

            // Code preview
            <div class="space-y-2">
                <label
                    class="text-sm font-semibold block"
                    style=move || format!("color: {}; opacity: 0.8;", text_color.get())
                >
                    "Code"
                </label>
                <pre
                    class="p-4 rounded-lg text-xs overflow-x-auto"
                    style="background: rgba(0,0,0,0.15); font-family: monospace;"
                >
                    <code style=move || format!("color: {};", text_color.get())>
                        {move || {
                            let l = label.get();
                            let a = match account_status.get() {
                                AccountStatus::Full => "Full",
                                AccountStatus::Avatar => "Avatar",
                                AccountStatus::Address => "Address",
                            };
                            let c = match chain_status.get() {
                                ChainStatus::Full => "Full",
                                ChainStatus::Icon => "Icon",
                                ChainStatus::Name => "Name",
                                ChainStatus::None => "None",
                            };
                            let b = show_balance.get();

                            format!(
r#"<ConnectButton
    label="{}"
    account_status=ResponsiveValue::new(AccountStatus::{})
    chain_status=ResponsiveValue::new(ChainStatus::{})
    show_balance=ResponsiveValue::new({})
/>"#,
                                l, a, c, b
                            )
                        }}
                    </code>
                </pre>
            </div>
        </div>
    }
}

/// Authentication status badge component
#[component]
fn AuthStatusBadge(
    text_color: Signal<&'static str>,
) -> impl IntoView {
    let auth = auth_status();
    let is_auth = is_authenticated();

    view! {
        <div
            class="flex items-center gap-3 p-3 rounded-lg"
            style="background: rgba(0,0,0,0.1);"
        >
            <span
                class="text-sm font-medium"
                style=move || format!("color: {};", text_color.get())
            >
                "🔐 Auth Status:"
            </span>
            <span
                class="px-2 py-1 rounded text-xs font-semibold"
                style=move || {
                    match auth.get() {
                        AuthenticationStatus::Authenticated => {
                            "background: rgba(52, 199, 89, 0.2); color: rgb(52, 199, 89);"
                        }
                        AuthenticationStatus::Loading => {
                            "background: rgba(255, 149, 0, 0.2); color: rgb(255, 149, 0);"
                        }
                        AuthenticationStatus::Unauthenticated => {
                            "background: rgba(128, 128, 128, 0.2); color: rgba(128, 128, 128, 0.8);"
                        }
                    }
                }
            >
                {move || match auth.get() {
                    AuthenticationStatus::Authenticated => "✓ Authenticated",
                    AuthenticationStatus::Loading => "⏳ Signing...",
                    AuthenticationStatus::Unauthenticated => "Not signed in",
                }}
            </span>
            // Show sign out button when authenticated
            <Show when=move || is_auth.get()>
                <button
                    class="px-2 py-1 rounded text-xs font-medium"
                    style="background: rgba(255, 59, 48, 0.2); color: rgb(255, 59, 48);"
                    on:click=move |_| nexum_kit::sign_out()
                >
                    "Sign Out"
                </button>
            </Show>
        </div>
    }
}

/// Demo component for ENS lookups - works without wallet connection
#[component]
fn EnsDemo(
    card_bg: Signal<&'static str>,
    text_color: Signal<&'static str>,
) -> impl IntoView {
    // Predefined addresses with known ENS names
    let known_addresses: Vec<(&'static str, &'static str)> = vec![
        ("vitalik.eth", "0xd8dA6BF26964aF9D7eEd9e03E53415D37aA96045"),
        ("nick.eth", "0xb8c2C29ee19D8307cb7255e1Cd9CbDE883A267d5"),
        ("brantly.eth", "0x983110309620D911731Ac0932219af06091b6744"),
    ];

    // Signal for the selected ENS name to look up
    let (selected_name, set_selected_name) = signal(Some("vitalik.eth".to_string()));

    // Signal for custom input
    let (custom_input, set_custom_input) = signal(String::new());

    // Use ENS context functions for the selected name
    let resolved_address = ens_address(selected_name.into());

    // For reverse lookup, we need an address signal
    let (lookup_address, set_lookup_address) = signal(None::<Address>);
    let resolved_name = ens_name(lookup_address.into());
    let resolved_avatar = ens_avatar(lookup_address.into());

    // When resolved_address changes, update lookup_address for reverse lookup demo
    Effect::new(move |_| {
        if let Some(addr) = resolved_address.data().get() {
            set_lookup_address.set(Some(addr));
        }
    });

    // Handler for selecting a predefined name
    let handle_select_name = move |name: &'static str| {
        set_selected_name.set(Some(name.to_string()));
        set_custom_input.set(String::new());
    };

    // Handler for custom lookup
    let handle_custom_lookup = move |_| {
        let input = custom_input.get();
        if !input.is_empty() {
            if input.contains('.') {
                // It's an ENS name
                set_selected_name.set(Some(input));
            } else if input.starts_with("0x") {
                // It's an address - do reverse lookup
                if let Ok(addr) = input.parse::<Address>() {
                    set_selected_name.set(None);
                    set_lookup_address.set(Some(addr));
                }
            }
        }
    };

    view! {
        <div
            class="rounded-2xl p-8 shadow-lg max-w-md w-full space-y-6 mt-6"
            style=move || format!(
                "background: {}; transition: background 0.3s ease;",
                card_bg.get()
            )
        >
            <h2
                class="text-2xl font-bold"
                style=move || format!("color: {};", text_color.get())
            >
                "🔍 ENS Lookup Demo"
            </h2>

            <p
                class="text-sm opacity-70"
                style=move || format!("color: {};", text_color.get())
            >
                "Try looking up ENS names and addresses - no wallet connection required!"
            </p>

            // Predefined buttons
            <div class="flex flex-wrap gap-2">
                {known_addresses.iter().map(|(name, _addr)| {
                    let name_static = *name;
                    view! {
                        <button
                            class="px-3 py-1 rounded-lg text-sm font-medium transition-all"
                            style=move || {
                                let is_selected = selected_name.get().as_deref() == Some(name_static);
                                if is_selected {
                                    "background: var(--nk-colors-accentColor); color: var(--nk-colors-accentColorForeground);"
                                } else {
                                    "background: rgba(128,128,128,0.2); color: inherit;"
                                }
                            }
                            on:click=move |_| handle_select_name(name_static)
                        >
                            {name_static}
                        </button>
                    }
                }).collect_view()}
            </div>

            // Custom input
            <div class="flex gap-2">
                <input
                    type="text"
                    placeholder="Enter ENS name or address..."
                    class="flex-1 px-3 py-2 rounded-lg text-sm"
                    style="background: rgba(0,0,0,0.1); border: 1px solid rgba(128,128,128,0.3); color: inherit;"
                    prop:value=move || custom_input.get()
                    on:input=move |ev| set_custom_input.set(event_target_value(&ev))
                    on:keypress=move |ev| {
                        if ev.key() == "Enter" {
                            handle_custom_lookup(());
                        }
                    }
                />
                <button
                    class="px-4 py-2 rounded-lg text-sm font-medium"
                    style="background: var(--nk-colors-accentColor); color: var(--nk-colors-accentColorForeground);"
                    on:click=move |_| handle_custom_lookup(())
                >
                    "Lookup"
                </button>
            </div>

            // Results display
            <div class="p-4 rounded-lg space-y-4" style="background: rgba(0,0,0,0.1);">
                // Avatar and info
                <div class="flex items-center gap-4">
                    // Avatar with emoji fallback
                    {move || {
                        let avatar_url: Option<String> = resolved_avatar.data().get();
                        let addr = resolved_address.data().get().or(lookup_address.get());

                        if let Some(ref url) = avatar_url {
                            let display_url: String = if url.starts_with("ipfs://") {
                                url.replace("ipfs://", "https://ipfs.io/ipfs/")
                            } else {
                                url.clone()
                            };
                            view! {
                                <img
                                    src=display_url
                                    alt="ENS Avatar"
                                    class="w-20 h-20 rounded-full object-cover"
                                    style="border: 3px solid var(--nk-colors-accentColor);"
                                />
                            }.into_any()
                        } else if let Some(addr) = addr {
                            // Use deterministic emoji avatar based on address
                            let (emoji, bg_color) = emoji_avatar_for_address(&addr);
                            view! {
                                <div
                                    class="w-20 h-20 rounded-full flex items-center justify-center text-3xl"
                                    style=format!("background: {};", bg_color)
                                >
                                    {emoji}
                                </div>
                            }.into_any()
                        } else {
                            view! {
                                <div
                                    class="w-20 h-20 rounded-full flex items-center justify-center text-3xl"
                                    style="background: var(--nk-colors-accentColor); color: var(--nk-colors-accentColorForeground);"
                                >
                                    "🔍"
                                </div>
                            }.into_any()
                        }
                    }}

                    <div class="flex-1 space-y-1">
                        // ENS Name (with truncation)
                        <p
                            class="text-xl font-bold"
                            style=move || format!("color: {};", text_color.get())
                        >
                            {move || {
                                // Show the name from either source, formatted
                                let name = resolved_name.data().get()
                                    .or_else(|| selected_name.get())
                                    .unwrap_or_else(|| "No name".to_string());
                                format_ens(&name)
                            }}
                        </p>

                        // Resolved Address
                        <p
                            class="text-xs font-mono opacity-70 break-all"
                            style=move || format!("color: {};", text_color.get())
                        >
                            {move || {
                                resolved_address.data().get()
                                    .or(lookup_address.get())
                                    .map(|addr| format!("{:?}", addr))
                                    .unwrap_or_else(|| "Resolving...".to_string())
                            }}
                        </p>
                    </div>
                </div>

                // Status indicators
                <div class="flex flex-wrap gap-2 text-xs">
                    <span
                        class="px-2 py-1 rounded"
                        style=move || {
                            if resolved_address.data().get().is_some() || lookup_address.get().is_some() {
                                "background: rgba(52, 199, 89, 0.2); color: rgb(52, 199, 89);"
                            } else {
                                "background: rgba(255, 149, 0, 0.2); color: rgb(255, 149, 0);"
                            }
                        }
                    >
                        {move || if resolved_address.data().get().is_some() || lookup_address.get().is_some() {
                            "✓ Address resolved"
                        } else {
                            "⏳ Resolving..."
                        }}
                    </span>

                    <span
                        class="px-2 py-1 rounded"
                        style=move || {
                            if resolved_avatar.data().get().is_some() {
                                "background: rgba(52, 199, 89, 0.2); color: rgb(52, 199, 89);"
                            } else {
                                "background: rgba(128, 128, 128, 0.2); color: rgba(128, 128, 128, 0.8);"
                            }
                        }
                    >
                        {move || if resolved_avatar.data().get().is_some() {
                            "✓ Avatar found"
                        } else {
                            "No avatar"
                        }}
                    </span>
                </div>
            </div>
        </div>
    }
}

#[component]
fn DemoSection(
    card_bg: Signal<&'static str>,
    text_color: Signal<&'static str>,
) -> impl IntoView {
    let state = lattice_state();
    let modal_state = use_modal_state();

    // Extract signals (which are Copy) for use in closures
    let status = state.status;
    let address = state.address;
    let chain = state.chain;
    let provider = state.provider;

    // ENS context functions - reactive to account address changes
    let ens_name_state = ens_name(Signal::derive(move || address.get()));
    let ens_avatar_state = ens_avatar(Signal::derive(move || address.get()));

    // Debug: Log connection status
    Effect::new({
        move |_| {
            tracing::info!("DemoSection - is_connected: {}, address: {:?}",
                status.get() == ConnectionStatus::Connected,
                address.get()
            );
        }
    });

    // Handler: Open Chain Modal
    let handle_open_chain_modal = move |_| {
        modal_state.open_chain();
    };

    // State for signing results
    let (signature_result, set_signature_result) = signal(None::<String>);
    let (typed_signature_result, set_typed_signature_result) = signal(None::<String>);
    let (send_tx_result, set_send_tx_result) = signal(None::<String>);

    // Reactive RPC read queries using context functions
    let my_balance = balance(Signal::derive(move || address.get())).build();
    let my_nonce = transaction_count(Signal::derive(move || address.get())).build();
    let current_block = block_number();
    let current_gas_price = gas_price();

    // Vitalik's address for demo
    let vitalik_addr: Address = "0xd8dA6BF26964aF9D7eEd9e03E53415D37aA96045"
        .parse()
        .unwrap();
    let vitalik_balance = balance(Signal::derive(move || Some(vitalik_addr))).build();

    // Handler: Personal Sign
    let handle_personal_sign = move |_| {
        // Read values before entering async context
        let addr = address.get_untracked();

        if addr.is_none() {
            set_signature_result.set(Some("No address connected".to_string()));
            return;
        }

        set_signature_result.set(Some("Signing...".to_string()));
        spawn_local(async move {
            let addr = addr.unwrap();
            match Eip1193Transport::get_ethereum() {
                Ok(ethereum) => {
                    let signer = Eip1193Signer::new(ethereum, addr);
                    let message = b"Hello from Nexum-Kit! This is a test message.";

                    match signer.sign_message(message).await {
                        Ok(signature) => {
                            let sig_str = format!("0x{}", hex::encode(signature.as_bytes()));
                            tracing::info!("Personal Sign signature: {}", sig_str);
                            set_signature_result.set(Some(sig_str));
                        }
                        Err(e) => {
                            let err_msg = format!("Sign failed: {:?}", e);
                            tracing::error!("{}", err_msg);
                            set_signature_result.set(Some(err_msg));
                        }
                    }
                }
                Err(e) => {
                    let err_msg = format!("Failed to get ethereum: {:?}", e);
                    tracing::error!("{}", err_msg);
                    set_signature_result.set(Some(err_msg));
                }
            }
        });
    };

    // Handler: EIP-712 Typed Data Sign
    let handle_typed_sign = move |_| {
        // Read values before entering async context
        let addr = address.get_untracked();
        let chain_id = chain.get_untracked().map(|c| c.id()).unwrap_or(1);

        if addr.is_none() {
            set_typed_signature_result.set(Some("No address connected".to_string()));
            return;
        }

        set_typed_signature_result.set(Some("Signing...".to_string()));
        spawn_local(async move {
            let addr = addr.unwrap();
            match Eip1193Transport::get_ethereum() {
                Ok(ethereum) => {
                    let signer = Eip1193Signer::new(ethereum, addr);

                    // Create EIP-712 typed data
                    let typed_data_json = serde_json::json!({
                        "types": {
                            "EIP712Domain": [
                                {"name": "name", "type": "string"},
                                {"name": "version", "type": "string"},
                                {"name": "chainId", "type": "uint256"}
                            ],
                            "Person": [
                                {"name": "name", "type": "string"},
                                {"name": "wallet", "type": "address"}
                            ]
                        },
                        "domain": {
                            "name": "Nexum-Kit",
                            "version": "1",
                            "chainId": chain_id
                        },
                        "primaryType": "Person",
                        "message": {
                            "name": "Alice",
                            "wallet": format!("{:?}", addr)
                        }
                    });

                    tracing::info!("EIP-712 typed data: {}", serde_json::to_string_pretty(&typed_data_json).unwrap());

                    let typed_data: TypedData = serde_json::from_value(typed_data_json).unwrap();

                    match signer.sign_dynamic_typed_data(&typed_data).await {
                        Ok(signature) => {
                            let sig_str = format!("0x{}", hex::encode(signature.as_bytes()));
                            tracing::info!("EIP-712 signature: {}", sig_str);
                            set_typed_signature_result.set(Some(sig_str));
                        }
                        Err(e) => {
                            let err_msg = format!("Sign failed: {:?}", e);
                            tracing::error!("{}", err_msg);
                            set_typed_signature_result.set(Some(err_msg));
                        }
                    }
                }
                Err(e) => {
                    let err_msg = format!("Failed to get ethereum: {:?}", e);
                    tracing::error!("{}", err_msg);
                    set_typed_signature_result.set(Some(err_msg));
                }
            }
        });
    };

    // Handler: Send Transaction
    let handle_send_transaction = move |_| {
        // Read values before entering async context
        let provider = provider.get_untracked();
        let addr = address.get_untracked();

        if provider.is_none() || addr.is_none() {
            set_send_tx_result.set(Some("Not connected".to_string()));
            return;
        }

        set_send_tx_result.set(Some("Switching to Gnosis Chain...".to_string()));
        spawn_local(async move {
            use alloy::rpc::types::TransactionRequest;

            let provider = provider.unwrap();
            let from_addr = addr.unwrap();

            // First, switch to Gnosis Chain (chain ID 100) using direct RPC call
            tracing::info!("Switching to Gnosis Chain...");

            // Get ethereum provider to switch chains
            match Eip1193Transport::get_ethereum() {
                Ok(ethereum) => {
                    // Call wallet_switchEthereumChain directly using the transport
                    let transport = Eip1193Transport::new(ethereum);

                    // Define the chain switch params structure
                    // serde_wasm_bindgen requires actual Rust structs, not serde_json::Value
                    #[derive(serde::Serialize)]
                    struct ChainIdParam {
                        #[serde(rename = "chainId")]
                        chain_id: String,
                    }

                    let switch_params = vec![ChainIdParam {
                        chain_id: "0x64".to_string(), // 100 in hex = Gnosis Chain
                    }];

                    match transport.request::<_, ()>("wallet_switchEthereumChain", switch_params).await {
                        Ok(_) => {
                            tracing::info!("Switched to Gnosis Chain");
                            set_send_tx_result.set(Some("Creating transaction on Gnosis...".to_string()));
                        }
                        Err(e) => {
                            let user_msg = format!("❌ {}", e.user_message());
                            tracing::error!("Chain switch error: {} (code: {})", e, e.code());
                            set_send_tx_result.set(Some(user_msg));
                            return;
                        }
                    }
                }
                Err(e) => {
                    let err_msg = format!("Failed to get ethereum: {:?}", e);
                    tracing::error!("{}", err_msg);
                    set_send_tx_result.set(Some(err_msg));
                    return;
                }
            }

            // Small delay to let the chain switch complete
            gloo_timers::future::sleep(std::time::Duration::from_millis(500)).await;

            // Create a transaction sending 0.00001 xDAI to self (10^13 wei)
            let tx = TransactionRequest::default()
                .from(from_addr)
                .to(from_addr)
                .value(alloy::primitives::U256::from(10_000_000_000_000u128)); // 0.00001 xDAI

            tracing::info!("Sending transaction on Gnosis Chain: {:?}", tx);
            set_send_tx_result.set(Some("Waiting for approval...".to_string()));

            match provider.send_transaction(tx).await {
                Ok(pending_tx) => {
                    let tx_hash = pending_tx.tx_hash();
                    let result = format!("✅ Tx sent on Gnosis!\nHash: {:?}\nView: https://gnosisscan.io/tx/{:?}", tx_hash, tx_hash);
                    tracing::info!("Transaction sent: {:?}", tx_hash);
                    set_send_tx_result.set(Some(result));
                }
                Err(e) => {
                    // Use the helper to extract EIP-1193 error and format user message
                    let user_msg = format_transport_error(&e);
                    tracing::error!("Transaction error: {}", e);
                    set_send_tx_result.set(Some(user_msg));
                }
            }
        });
    };

    view! {
        <Show when=move || status.get() == ConnectionStatus::Connected>
            <div
                class="rounded-2xl p-8 shadow-lg max-w-md w-full space-y-6 mt-6"
                style=move || format!(
                    "background: {}; transition: background 0.3s ease;",
                    card_bg.get()
                )
            >
                // Account Info Section with ENS
                <div class="space-y-4">
                    <h2
                        class="text-2xl font-bold"
                        style=move || format!("color: {};", text_color.get())
                    >
                        "👤 Account Info"
                    </h2>

                    // ENS Avatar and Name display
                    <div class="flex items-center gap-4 p-4 rounded-lg" style="background: rgba(0,0,0,0.1);">
                        // Avatar with emoji fallback
                        {move || {
                            let avatar_url: Option<String> = ens_avatar_state.data().get();
                            let addr = address.get();

                            if let Some(ref url) = avatar_url {
                                // Handle IPFS URLs by converting to gateway
                                let display_url: String = if url.starts_with("ipfs://") {
                                    url.replace("ipfs://", "https://ipfs.io/ipfs/")
                                } else {
                                    url.clone()
                                };
                                view! {
                                    <img
                                        src=display_url
                                        alt="ENS Avatar"
                                        class="w-16 h-16 rounded-full object-cover"
                                        style="border: 2px solid var(--nk-colors-accentColor);"
                                    />
                                }.into_any()
                            } else if let Some(addr) = addr {
                                // Use deterministic emoji avatar based on address
                                let (emoji, bg_color) = emoji_avatar_for_address(&addr);
                                view! {
                                    <div
                                        class="w-16 h-16 rounded-full flex items-center justify-center text-2xl"
                                        style=format!("background: {};", bg_color)
                                    >
                                        {emoji}
                                    </div>
                                }.into_any()
                            } else {
                                // No address - generic placeholder
                                view! {
                                    <div
                                        class="w-16 h-16 rounded-full flex items-center justify-center text-2xl"
                                        style="background: var(--nk-colors-accentColor); color: var(--nk-colors-accentColorForeground);"
                                    >
                                        "👤"
                                    </div>
                                }.into_any()
                            }
                        }}

                        // Name and Address
                        <div class="flex-1">
                            // ENS Name (if available, with truncation)
                            {move || ens_name_state.data().get().map(|name| {
                                let formatted = format_ens(&name);
                                let title = formatted.clone();
                                view! {
                                    <p
                                        class="text-lg font-bold"
                                        style=move || format!("color: {};", text_color.get())
                                        title=title
                                    >
                                        {formatted}
                                    </p>
                                }
                            })}

                            // Address (truncated)
                            <p
                                class="text-sm font-mono opacity-70"
                                style=move || format!("color: {};", text_color.get())
                            >
                                {move || address.get().map(|addr| {
                                    let addr_str = format!("{:?}", addr);
                                    format!("{}...{}", &addr_str[..6], &addr_str[addr_str.len()-4..])
                                }).unwrap_or_default()}
                            </p>

                            // Chain ID
                            <p
                                class="text-xs opacity-50"
                                style=move || format!("color: {};", text_color.get())
                            >
                                {move || chain.get().map(|c| format!("Chain: {:?}", c)).unwrap_or_default()}
                            </p>
                        </div>
                    </div>

                    // Switch Network Button
                    <button
                        class="w-full px-4 py-3 rounded-lg font-medium text-sm"
                        style="background: var(--nk-colors-accentColor); color: var(--nk-colors-accentColorForeground);"
                        on:click=handle_open_chain_modal
                    >
                        "🔗 Switch Network"
                    </button>
                </div>

                // Wallet Signing Section
                <div class="space-y-4 pt-4 border-t" style="border-color: rgba(128,128,128,0.2);">
                    <h2
                        class="text-2xl font-bold"
                        style=move || format!("color: {};", text_color.get())
                    >
                        "🔐 Wallet Signing"
                    </h2>

                    <div class="flex flex-col gap-2">
                        <button
                            class="px-4 py-2 rounded-lg font-medium text-sm"
                            style="background: var(--nk-colors-accentColor); color: var(--nk-colors-accentColorForeground);"
                            on:click=handle_personal_sign
                            disabled=move || status.get() == ConnectionStatus::Connecting
                        >
                            "Sign Message (personal_sign)"
                        </button>

                        {move || signature_result.get().map(|sig| view! {
                            <div
                                class="p-3 rounded-lg text-xs break-all"
                                style="background: rgba(0,0,0,0.1);"
                            >
                                <code style=move || format!("color: {};", text_color.get())>
                                    {sig}
                                </code>
                            </div>
                        })}
                    </div>

                    <div class="flex flex-col gap-2">
                        <button
                            class="px-4 py-2 rounded-lg font-medium text-sm"
                            style="background: var(--nk-colors-accentColor); color: var(--nk-colors-accentColorForeground);"
                            on:click=handle_typed_sign
                            disabled=move || status.get() == ConnectionStatus::Connecting
                        >
                            "Sign Typed Data (EIP-712)"
                        </button>

                        {move || typed_signature_result.get().map(|sig| view! {
                            <div
                                class="p-3 rounded-lg text-xs break-all"
                                style="background: rgba(0,0,0,0.1);"
                            >
                                <code style=move || format!("color: {};", text_color.get())>
                                    {sig}
                                </code>
                            </div>
                        })}
                    </div>
                </div>

                // RPC Read Section - Reactive queries using context functions
                <div class="space-y-4 pt-4 border-t" style="border-color: rgba(128,128,128,0.2);">
                    <div class="flex justify-between items-center">
                        <h2
                            class="text-2xl font-bold"
                            style=move || format!("color: {};", text_color.get())
                        >
                            "📡 RPC Read Operations"
                        </h2>
                        <span
                            class="text-xs px-2 py-1 rounded-full font-medium"
                            style="background: var(--nk-colors-accentColor); color: var(--nk-colors-accentColorForeground);"
                        >
                            {move || chain.get().map(|c| format!("{:?}", c)).unwrap_or_else(|| "Unknown".to_string())}
                        </span>
                    </div>
                    <p
                        class="text-sm opacity-70"
                        style=move || format!("color: {};", text_color.get())
                    >
                        "Values update automatically when chain or account changes"
                    </p>

                    // My Balance
                    <div class="flex justify-between items-center p-3 rounded-lg" style="background: rgba(0,0,0,0.1);">
                        <span
                            class="text-sm font-medium"
                            style=move || format!("color: {};", text_color.get())
                        >
                            "My Balance"
                        </span>
                        <span
                            class="text-sm font-mono"
                            style=move || format!("color: {};", text_color.get())
                        >
                            {move || {
                                let symbol = native_symbol(chain.get());
                                if my_balance.is_loading() {
                                    "Loading...".to_string()
                                } else if let Some(bal) = my_balance.data().get() {
                                    let amount = bal.to::<u128>() as f64 / 1e18;
                                    format!("{:.6} {}", amount, symbol)
                                } else if my_balance.error().get().is_some() {
                                    "Error".to_string()
                                } else {
                                    "-".to_string()
                                }
                            }}
                        </span>
                    </div>

                    // My Nonce (Transaction Count)
                    <div class="flex justify-between items-center p-3 rounded-lg" style="background: rgba(0,0,0,0.1);">
                        <span
                            class="text-sm font-medium"
                            style=move || format!("color: {};", text_color.get())
                        >
                            "My Nonce"
                        </span>
                        <span
                            class="text-sm font-mono"
                            style=move || format!("color: {};", text_color.get())
                        >
                            {move || {
                                if my_nonce.is_loading() {
                                    "Loading...".to_string()
                                } else if let Some(nonce) = my_nonce.data().get() {
                                    format!("{}", nonce)
                                } else if my_nonce.error().get().is_some() {
                                    "Error".to_string()
                                } else {
                                    "-".to_string()
                                }
                            }}
                        </span>
                    </div>

                    // Vitalik's Balance (on current chain)
                    <div class="flex justify-between items-center p-3 rounded-lg" style="background: rgba(0,0,0,0.1);">
                        <span
                            class="text-sm font-medium"
                            style=move || format!("color: {};", text_color.get())
                        >
                            "vitalik.eth"
                        </span>
                        <span
                            class="text-sm font-mono"
                            style=move || format!("color: {};", text_color.get())
                        >
                            {move || {
                                let symbol = native_symbol(chain.get());
                                if vitalik_balance.is_loading() {
                                    "Loading...".to_string()
                                } else if let Some(bal) = vitalik_balance.data().get() {
                                    let amount = bal.to::<u128>() as f64 / 1e18;
                                    format!("{:.6} {}", amount, symbol)
                                } else if vitalik_balance.error().get().is_some() {
                                    "Error".to_string()
                                } else {
                                    "-".to_string()
                                }
                            }}
                        </span>
                    </div>

                    // Current Block Number
                    <div class="flex justify-between items-center p-3 rounded-lg" style="background: rgba(0,0,0,0.1);">
                        <span
                            class="text-sm font-medium"
                            style=move || format!("color: {};", text_color.get())
                        >
                            "Block Number"
                        </span>
                        <span
                            class="text-sm font-mono"
                            style=move || format!("color: {};", text_color.get())
                        >
                            {move || {
                                if current_block.is_loading() {
                                    "Loading...".to_string()
                                } else if let Some(block) = current_block.data().get() {
                                    format!("#{}", block)
                                } else if current_block.error().get().is_some() {
                                    "Error".to_string()
                                } else {
                                    "-".to_string()
                                }
                            }}
                        </span>
                    </div>

                    // Current Gas Price
                    <div class="flex justify-between items-center p-3 rounded-lg" style="background: rgba(0,0,0,0.1);">
                        <span
                            class="text-sm font-medium"
                            style=move || format!("color: {};", text_color.get())
                        >
                            "Gas Price"
                        </span>
                        <span
                            class="text-sm font-mono"
                            style=move || format!("color: {};", text_color.get())
                        >
                            {move || {
                                if current_gas_price.is_loading() {
                                    "Loading...".to_string()
                                } else if let Some(price) = current_gas_price.data().get() {
                                    let gwei = price as f64 / 1e9;
                                    format!("{:.2} Gwei", gwei)
                                } else if current_gas_price.error().get().is_some() {
                                    "Error".to_string()
                                } else {
                                    "-".to_string()
                                }
                            }}
                        </span>
                    </div>
                </div>

                // RPC Write Section
                <div class="space-y-4 pt-4 border-t" style="border-color: rgba(128,128,128,0.2);">
                    <h2
                        class="text-2xl font-bold"
                        style=move || format!("color: {};", text_color.get())
                    >
                        "✍️ RPC Write Operations"
                    </h2>

                    <div class="flex flex-col gap-2">
                        <button
                            class="px-4 py-2 rounded-lg font-medium text-sm"
                            style="background: var(--nk-colors-accentColor); color: var(--nk-colors-accentColorForeground);"
                            on:click=handle_send_transaction
                            disabled=move || status.get() == ConnectionStatus::Connecting
                        >
                            "Send 0.00001 xDAI on Gnosis Chain"
                        </button>

                        {move || send_tx_result.get().map(|result| view! {
                            <div
                                class="p-3 rounded-lg text-sm break-all"
                                style="background: rgba(0,0,0,0.1);"
                            >
                                <span style=move || format!("color: {};", text_color.get())>
                                    {result}
                                </span>
                            </div>
                        })}
                    </div>
                </div>
            </div>
        </Show>
    }
}
