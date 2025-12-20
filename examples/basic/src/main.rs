use std::sync::Arc;

use leptos::prelude::*;
use leptos::callback::{Callback, UnsyncCallback};
use leptos::task::spawn_local;
use nexum_kit::prelude::*;
use nexum_kit::components::modals::{ConnectModal, ConnectModalFooter, AccountModal, ChainModal};
use nexum_kit::components::{AccountStatus, ChainStatus, ResponsiveValue};
use nexum_kit::state::modal::use_modal_state;
use nexum_kit::context::{ens_name, ens_avatar, ens_address};
use nexum_kit::utils::{format_ens, emoji_avatar_for_address};
use nexum_kit::theme::{LightTheme, DarkTheme, MidnightTheme, ThemeOptions, BorderRadius, FontStack, OverlayBlur};
use nexum_kit::config::{chains, ConnectorGroup};
use nexum_kit::{MetaMaskConnector};
use alloy::signers::Signer;
use alloy::dyn_abi::eip712::TypedData;
use alloy::primitives::Address;
use alloy_eip1193::prelude::*;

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

#[component]
fn App() -> impl IntoView {
    let (theme_mode, set_theme_mode) = signal(ThemeMode::Light);

    let bg_color = Callback::new(move |_: ()| match theme_mode.get() {
        ThemeMode::Light => "#f5f5f5",
        ThemeMode::Dark => "#1A1B1F",
        ThemeMode::Midnight => "#000",
    });

    let text_color = Callback::new(move |_: ()| match theme_mode.get() {
        ThemeMode::Light => "#25292E",
        ThemeMode::Dark => "#FFF",
        ThemeMode::Midnight => "#FFF",
    });

    let card_bg = Callback::new(move |_: ()| match theme_mode.get() {
        ThemeMode::Light => "#FFF",
        ThemeMode::Dark => "#1A1B1F",
        ThemeMode::Midnight => "#000",
    });

    let handle_theme_toggle = UnsyncCallback::new(move |_: leptos::ev::MouseEvent| {
        set_theme_mode.set(theme_mode.get().next());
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

    view! {
        {move || match theme_mode.get() {
            ThemeMode::Light => view! {
                <NexumKitProvider config=config.clone() theme=LightTheme theme_options=theme_options.clone()>
                    <AppContent
                        theme_mode=theme_mode
                        bg_color=bg_color
                        text_color=text_color
                        card_bg=card_bg
                        on_toggle=handle_theme_toggle
                    />
                </NexumKitProvider>
            }.into_any(),
            ThemeMode::Dark => view! {
                <NexumKitProvider config=config.clone() theme=DarkTheme theme_options=theme_options.clone()>
                    <AppContent
                        theme_mode=theme_mode
                        bg_color=bg_color
                        text_color=text_color
                        card_bg=card_bg
                        on_toggle=handle_theme_toggle
                    />
                </NexumKitProvider>
            }.into_any(),
            ThemeMode::Midnight => view! {
                <NexumKitProvider config=config.clone() theme=MidnightTheme theme_options=theme_options.clone()>
                    <AppContent
                        theme_mode=theme_mode
                        bg_color=bg_color
                        text_color=text_color
                        card_bg=card_bg
                        on_toggle=handle_theme_toggle
                    />
                </NexumKitProvider>
            }.into_any(),
        }}
    }
}

#[component]
fn AppContent(
    theme_mode: ReadSignal<ThemeMode>,
    bg_color: Callback<(), &'static str>,
    text_color: Callback<(), &'static str>,
    card_bg: Callback<(), &'static str>,
    on_toggle: UnsyncCallback<leptos::ev::MouseEvent>,
) -> impl IntoView {
    // Toggle for showing ConnectModal footer
    let (show_footer, set_show_footer) = signal(true);

    view! {
        <div
            class="min-h-screen flex flex-col items-center justify-center gap-6 p-4"
            style=move || format!("background: {}; transition: background 0.3s ease;", bg_color.run(()))
        >
            <div class="text-center space-y-2">
                <h1
                    class="text-5xl font-bold"
                    style=move || format!(
                        "color: {}; transition: color 0.3s ease;",
                        text_color.run(())
                    )
                >
                    "Nexum-Kit"
                </h1>
                <p
                    class="text-lg"
                    style=move || format!("color: {}; opacity: 0.8;", text_color.run(()))
                >
                    "Phase 2: Core Components Complete ✨"
                </p>
            </div>

            <div
                class="rounded-2xl p-8 shadow-lg max-w-md w-full space-y-4"
                style=move || format!(
                    "background: {}; transition: background 0.3s ease;",
                    card_bg.run(())
                )
            >
                <div class="flex justify-between items-center mb-4">
                    <h2
                        class="text-2xl font-bold"
                        style=move || format!("color: {};", text_color.run(()))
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
                            on:click=move |ev| on_toggle.run(ev)
                        >
                            {move || format!("Theme: {}", theme_mode.get().name())}
                        </button>
                    </div>
                </div>

                // Footer toggle
                <div class="flex items-center gap-2 mb-2">
                    <label
                        class="text-sm flex items-center gap-2 cursor-pointer"
                        style=move || format!("color: {};", text_color.run(()))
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
                    style=move || format!("color: {}; opacity: 0.8;", text_color.run(()))
                >
                    <li>"✅ Theme system with CSS variables"</li>
                    <li>"✅ Modal state management"</li>
                    <li>"✅ Animated dialog component"</li>
                    <li>"✅ Connect button with theming"</li>
                    <li>"✅ Light, Dark & Midnight themes"</li>
                    <li>"✅ Box & Text primitive components"</li>
                </ul>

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
                    style=move || format!("color: {}; opacity: 0.6;", text_color.run(()))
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

/// Component showing all ConnectButton permutations
#[component]
fn ConnectButtonPermutations(
    text_color: Callback<(), &'static str>,
) -> impl IntoView {
    view! {
        <div class="pt-6 space-y-6">
            <h3
                class="text-xl font-bold"
                style=move || format!("color: {};", text_color.run(()))
            >
                "ConnectButton Permutations"
            </h3>
            <p
                class="text-sm opacity-70"
                style=move || format!("color: {};", text_color.run(()))
            >
                "All prop combinations (connect wallet to see connected state variations)"
            </p>

            // Custom Labels
            <div class="space-y-2">
                <h4
                    class="text-sm font-semibold opacity-60"
                    style=move || format!("color: {};", text_color.run(()))
                >
                    "Custom Labels"
                </h4>
                <div class="flex flex-wrap gap-3">
                    <div class="flex flex-col items-start gap-1">
                        <span class="text-xs opacity-50" style=move || format!("color: {};", text_color.run(()))>"Default"</span>
                        <ConnectButton />
                    </div>
                    <div class="flex flex-col items-start gap-1">
                        <span class="text-xs opacity-50" style=move || format!("color: {};", text_color.run(()))>"\"Sign In\""</span>
                        <ConnectButton label="Sign In".to_string() />
                    </div>
                    <div class="flex flex-col items-start gap-1">
                        <span class="text-xs opacity-50" style=move || format!("color: {};", text_color.run(()))>"\"Login\""</span>
                        <ConnectButton label="Login".to_string() />
                    </div>
                </div>
            </div>

            // Account Status Variations
            <div class="space-y-2">
                <h4
                    class="text-sm font-semibold opacity-60"
                    style=move || format!("color: {};", text_color.run(()))
                >
                    "accountStatus Variations"
                </h4>
                <div class="flex flex-wrap gap-3">
                    <div class="flex flex-col items-start gap-1">
                        <span class="text-xs opacity-50" style=move || format!("color: {};", text_color.run(()))>"Full (default)"</span>
                        <ConnectButton account_status=ResponsiveValue::new(AccountStatus::Full) />
                    </div>
                    <div class="flex flex-col items-start gap-1">
                        <span class="text-xs opacity-50" style=move || format!("color: {};", text_color.run(()))>"Avatar only"</span>
                        <ConnectButton account_status=ResponsiveValue::new(AccountStatus::Avatar) />
                    </div>
                    <div class="flex flex-col items-start gap-1">
                        <span class="text-xs opacity-50" style=move || format!("color: {};", text_color.run(()))>"Address only"</span>
                        <ConnectButton account_status=ResponsiveValue::new(AccountStatus::Address) />
                    </div>
                </div>
            </div>

            // Chain Status Variations
            <div class="space-y-2">
                <h4
                    class="text-sm font-semibold opacity-60"
                    style=move || format!("color: {};", text_color.run(()))
                >
                    "chainStatus Variations"
                </h4>
                <div class="flex flex-wrap gap-3">
                    <div class="flex flex-col items-start gap-1">
                        <span class="text-xs opacity-50" style=move || format!("color: {};", text_color.run(()))>"Full"</span>
                        <ConnectButton chain_status=ResponsiveValue::new(ChainStatus::Full) />
                    </div>
                    <div class="flex flex-col items-start gap-1">
                        <span class="text-xs opacity-50" style=move || format!("color: {};", text_color.run(()))>"Icon only"</span>
                        <ConnectButton chain_status=ResponsiveValue::new(ChainStatus::Icon) />
                    </div>
                    <div class="flex flex-col items-start gap-1">
                        <span class="text-xs opacity-50" style=move || format!("color: {};", text_color.run(()))>"Name only"</span>
                        <ConnectButton chain_status=ResponsiveValue::new(ChainStatus::Name) />
                    </div>
                    <div class="flex flex-col items-start gap-1">
                        <span class="text-xs opacity-50" style=move || format!("color: {};", text_color.run(()))>"None (hidden)"</span>
                        <ConnectButton chain_status=ResponsiveValue::new(ChainStatus::None) />
                    </div>
                </div>
            </div>

            // Show Balance Variations
            <div class="space-y-2">
                <h4
                    class="text-sm font-semibold opacity-60"
                    style=move || format!("color: {};", text_color.run(()))
                >
                    "showBalance Variations"
                </h4>
                <div class="flex flex-wrap gap-3">
                    <div class="flex flex-col items-start gap-1">
                        <span class="text-xs opacity-50" style=move || format!("color: {};", text_color.run(()))>"Balance shown"</span>
                        <ConnectButton show_balance=ResponsiveValue::new(true) />
                    </div>
                    <div class="flex flex-col items-start gap-1">
                        <span class="text-xs opacity-50" style=move || format!("color: {};", text_color.run(()))>"Balance hidden"</span>
                        <ConnectButton show_balance=ResponsiveValue::new(false) />
                    </div>
                </div>
            </div>

            // Minimal Configurations
            <div class="space-y-2">
                <h4
                    class="text-sm font-semibold opacity-60"
                    style=move || format!("color: {};", text_color.run(()))
                >
                    "Minimal Configurations"
                </h4>
                <div class="flex flex-wrap gap-3">
                    <div class="flex flex-col items-start gap-1">
                        <span class="text-xs opacity-50" style=move || format!("color: {};", text_color.run(()))>"Avatar only, no chain"</span>
                        <ConnectButton
                            account_status=ResponsiveValue::new(AccountStatus::Avatar)
                            chain_status=ResponsiveValue::new(ChainStatus::None)
                            show_balance=ResponsiveValue::new(false)
                        />
                    </div>
                    <div class="flex flex-col items-start gap-1">
                        <span class="text-xs opacity-50" style=move || format!("color: {};", text_color.run(()))>"Address + icon chain"</span>
                        <ConnectButton
                            account_status=ResponsiveValue::new(AccountStatus::Address)
                            chain_status=ResponsiveValue::new(ChainStatus::Icon)
                            show_balance=ResponsiveValue::new(false)
                        />
                    </div>
                </div>
            </div>

            // Responsive Configurations
            <div class="space-y-2">
                <h4
                    class="text-sm font-semibold opacity-60"
                    style=move || format!("color: {};", text_color.run(()))
                >
                    "Responsive Configurations (resize window to see)"
                </h4>
                <div class="flex flex-wrap gap-3">
                    <div class="flex flex-col items-start gap-1">
                        <span class="text-xs opacity-50" style=move || format!("color: {};", text_color.run(()))>"Mobile: avatar / Desktop: full"</span>
                        <ConnectButton
                            account_status=ResponsiveValue::responsive(AccountStatus::Avatar, AccountStatus::Full)
                        />
                    </div>
                    <div class="flex flex-col items-start gap-1">
                        <span class="text-xs opacity-50" style=move || format!("color: {};", text_color.run(()))>"Mobile: no chain / Desktop: full chain"</span>
                        <ConnectButton
                            chain_status=ResponsiveValue::responsive(ChainStatus::None, ChainStatus::Full)
                        />
                    </div>
                    <div class="flex flex-col items-start gap-1">
                        <span class="text-xs opacity-50" style=move || format!("color: {};", text_color.run(()))>"Mobile-optimized (RainbowKit default)"</span>
                        <ConnectButton
                            account_status=ResponsiveValue::responsive(AccountStatus::Full, AccountStatus::Full)
                            chain_status=ResponsiveValue::responsive(ChainStatus::Icon, ChainStatus::Full)
                            show_balance=ResponsiveValue::responsive(false, true)
                        />
                    </div>
                </div>
            </div>

            // Full Matrix: accountStatus x chainStatus
            <div class="space-y-2">
                <h4
                    class="text-sm font-semibold opacity-60"
                    style=move || format!("color: {};", text_color.run(()))
                >
                    "Full Matrix: accountStatus × chainStatus"
                </h4>
                <div class="overflow-x-auto">
                    <table class="text-xs" style="border-collapse: collapse;">
                        <thead>
                            <tr>
                                <th class="p-2 border border-gray-500/30" style=move || format!("color: {};", text_color.run(()))></th>
                                <th class="p-2 border border-gray-500/30" style=move || format!("color: {};", text_color.run(()))>"chain: full"</th>
                                <th class="p-2 border border-gray-500/30" style=move || format!("color: {};", text_color.run(()))>"chain: icon"</th>
                                <th class="p-2 border border-gray-500/30" style=move || format!("color: {};", text_color.run(()))>"chain: name"</th>
                                <th class="p-2 border border-gray-500/30" style=move || format!("color: {};", text_color.run(()))>"chain: none"</th>
                            </tr>
                        </thead>
                        <tbody>
                            <tr>
                                <td class="p-2 border border-gray-500/30 font-medium" style=move || format!("color: {};", text_color.run(()))>"account: full"</td>
                                <td class="p-2 border border-gray-500/30">
                                    <ConnectButton
                                        account_status=ResponsiveValue::new(AccountStatus::Full)
                                        chain_status=ResponsiveValue::new(ChainStatus::Full)
                                        show_balance=ResponsiveValue::new(false)
                                    />
                                </td>
                                <td class="p-2 border border-gray-500/30">
                                    <ConnectButton
                                        account_status=ResponsiveValue::new(AccountStatus::Full)
                                        chain_status=ResponsiveValue::new(ChainStatus::Icon)
                                        show_balance=ResponsiveValue::new(false)
                                    />
                                </td>
                                <td class="p-2 border border-gray-500/30">
                                    <ConnectButton
                                        account_status=ResponsiveValue::new(AccountStatus::Full)
                                        chain_status=ResponsiveValue::new(ChainStatus::Name)
                                        show_balance=ResponsiveValue::new(false)
                                    />
                                </td>
                                <td class="p-2 border border-gray-500/30">
                                    <ConnectButton
                                        account_status=ResponsiveValue::new(AccountStatus::Full)
                                        chain_status=ResponsiveValue::new(ChainStatus::None)
                                        show_balance=ResponsiveValue::new(false)
                                    />
                                </td>
                            </tr>
                            <tr>
                                <td class="p-2 border border-gray-500/30 font-medium" style=move || format!("color: {};", text_color.run(()))>"account: avatar"</td>
                                <td class="p-2 border border-gray-500/30">
                                    <ConnectButton
                                        account_status=ResponsiveValue::new(AccountStatus::Avatar)
                                        chain_status=ResponsiveValue::new(ChainStatus::Full)
                                        show_balance=ResponsiveValue::new(false)
                                    />
                                </td>
                                <td class="p-2 border border-gray-500/30">
                                    <ConnectButton
                                        account_status=ResponsiveValue::new(AccountStatus::Avatar)
                                        chain_status=ResponsiveValue::new(ChainStatus::Icon)
                                        show_balance=ResponsiveValue::new(false)
                                    />
                                </td>
                                <td class="p-2 border border-gray-500/30">
                                    <ConnectButton
                                        account_status=ResponsiveValue::new(AccountStatus::Avatar)
                                        chain_status=ResponsiveValue::new(ChainStatus::Name)
                                        show_balance=ResponsiveValue::new(false)
                                    />
                                </td>
                                <td class="p-2 border border-gray-500/30">
                                    <ConnectButton
                                        account_status=ResponsiveValue::new(AccountStatus::Avatar)
                                        chain_status=ResponsiveValue::new(ChainStatus::None)
                                        show_balance=ResponsiveValue::new(false)
                                    />
                                </td>
                            </tr>
                            <tr>
                                <td class="p-2 border border-gray-500/30 font-medium" style=move || format!("color: {};", text_color.run(()))>"account: address"</td>
                                <td class="p-2 border border-gray-500/30">
                                    <ConnectButton
                                        account_status=ResponsiveValue::new(AccountStatus::Address)
                                        chain_status=ResponsiveValue::new(ChainStatus::Full)
                                        show_balance=ResponsiveValue::new(false)
                                    />
                                </td>
                                <td class="p-2 border border-gray-500/30">
                                    <ConnectButton
                                        account_status=ResponsiveValue::new(AccountStatus::Address)
                                        chain_status=ResponsiveValue::new(ChainStatus::Icon)
                                        show_balance=ResponsiveValue::new(false)
                                    />
                                </td>
                                <td class="p-2 border border-gray-500/30">
                                    <ConnectButton
                                        account_status=ResponsiveValue::new(AccountStatus::Address)
                                        chain_status=ResponsiveValue::new(ChainStatus::Name)
                                        show_balance=ResponsiveValue::new(false)
                                    />
                                </td>
                                <td class="p-2 border border-gray-500/30">
                                    <ConnectButton
                                        account_status=ResponsiveValue::new(AccountStatus::Address)
                                        chain_status=ResponsiveValue::new(ChainStatus::None)
                                        show_balance=ResponsiveValue::new(false)
                                    />
                                </td>
                            </tr>
                        </tbody>
                    </table>
                </div>
            </div>

            // With Balance
            <div class="space-y-2">
                <h4
                    class="text-sm font-semibold opacity-60"
                    style=move || format!("color: {};", text_color.run(()))
                >
                    "With Balance Shown"
                </h4>
                <div class="flex flex-wrap gap-3">
                    <div class="flex flex-col items-start gap-1">
                        <span class="text-xs opacity-50" style=move || format!("color: {};", text_color.run(()))>"Full + balance"</span>
                        <ConnectButton
                            account_status=ResponsiveValue::new(AccountStatus::Full)
                            chain_status=ResponsiveValue::new(ChainStatus::Full)
                            show_balance=ResponsiveValue::new(true)
                        />
                    </div>
                    <div class="flex flex-col items-start gap-1">
                        <span class="text-xs opacity-50" style=move || format!("color: {};", text_color.run(()))>"Avatar + balance"</span>
                        <ConnectButton
                            account_status=ResponsiveValue::new(AccountStatus::Avatar)
                            chain_status=ResponsiveValue::new(ChainStatus::Icon)
                            show_balance=ResponsiveValue::new(true)
                        />
                    </div>
                    <div class="flex flex-col items-start gap-1">
                        <span class="text-xs opacity-50" style=move || format!("color: {};", text_color.run(()))>"Address + balance"</span>
                        <ConnectButton
                            account_status=ResponsiveValue::new(AccountStatus::Address)
                            chain_status=ResponsiveValue::new(ChainStatus::None)
                            show_balance=ResponsiveValue::new(true)
                        />
                    </div>
                </div>
            </div>
        </div>
    }
}

/// Demo component for ENS lookups - works without wallet connection
#[component]
fn EnsDemo(
    card_bg: Callback<(), &'static str>,
    text_color: Callback<(), &'static str>,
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
        if let Some(addr) = resolved_address.data.get() {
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
                card_bg.run(())
            )
        >
            <h2
                class="text-2xl font-bold"
                style=move || format!("color: {};", text_color.run(()))
            >
                "🔍 ENS Lookup Demo"
            </h2>

            <p
                class="text-sm opacity-70"
                style=move || format!("color: {};", text_color.run(()))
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
                        let avatar_url = resolved_avatar.data.get();
                        let addr = resolved_address.data.get().or(lookup_address.get());

                        if let Some(url) = avatar_url {
                            let display_url = if url.starts_with("ipfs://") {
                                url.replace("ipfs://", "https://ipfs.io/ipfs/")
                            } else {
                                url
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
                            style=move || format!("color: {};", text_color.run(()))
                        >
                            {move || {
                                // Show the name from either source, formatted
                                let name = resolved_name.data.get()
                                    .or_else(|| selected_name.get())
                                    .unwrap_or_else(|| "No name".to_string());
                                format_ens(&name)
                            }}
                        </p>

                        // Resolved Address
                        <p
                            class="text-xs font-mono opacity-70 break-all"
                            style=move || format!("color: {};", text_color.run(()))
                        >
                            {move || {
                                resolved_address.data.get()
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
                            if resolved_address.data.get().is_some() || lookup_address.get().is_some() {
                                "background: rgba(52, 199, 89, 0.2); color: rgb(52, 199, 89);"
                            } else {
                                "background: rgba(255, 149, 0, 0.2); color: rgb(255, 149, 0);"
                            }
                        }
                    >
                        {move || if resolved_address.data.get().is_some() || lookup_address.get().is_some() {
                            "✓ Address resolved"
                        } else {
                            "⏳ Resolving..."
                        }}
                    </span>

                    <span
                        class="px-2 py-1 rounded"
                        style=move || {
                            if resolved_avatar.data.get().is_some() {
                                "background: rgba(52, 199, 89, 0.2); color: rgb(52, 199, 89);"
                            } else {
                                "background: rgba(128, 128, 128, 0.2); color: rgba(128, 128, 128, 0.8);"
                            }
                        }
                    >
                        {move || if resolved_avatar.data.get().is_some() {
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
    card_bg: Callback<(), &'static str>,
    text_color: Callback<(), &'static str>,
) -> impl IntoView {
    let state = account_state();
    let modal_state = use_modal_state();

    // ENS context functions - reactive to account address changes
    let ens_name_state = ens_name(Signal::derive(move || state.address.get()));
    let ens_avatar_state = ens_avatar(Signal::derive(move || state.address.get()));

    // Debug: Log connection status
    Effect::new({
        move |_| {
            tracing::info!("DemoSection - is_connected: {}, address: {:?}",
                state.is_connected(),
                state.address.get()
            );
        }
    });

    // Handler: Open Chain Modal
    let handle_open_chain_modal = move |_| {
        modal_state.open_chain();
    };

    // State for results
    let (signature_result, set_signature_result) = signal(None::<String>);
    let (typed_signature_result, set_typed_signature_result) = signal(None::<String>);
    let (balance_result, set_balance_result) = signal(None::<String>);
    let (vitalik_balance_result, set_vitalik_balance_result) = signal(None::<String>);
    let (block_number_result, set_block_number_result) = signal(None::<String>);
    let (send_tx_result, set_send_tx_result) = signal(None::<String>);

    // Handler: Personal Sign
    let handle_personal_sign = move |_| {
        // Read values before entering async context
        let addr = state.address.get_untracked();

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
        let addr = state.address.get_untracked();
        let chain_id = state.chain.get_untracked().map(|c| c.id()).unwrap_or(1);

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

    // Handler: Fetch My Balance
    let handle_fetch_my_balance = move |_| {
        // Read values before entering async context
        let provider = state.provider.get_untracked();
        let addr = state.address.get_untracked();

        if provider.is_none() || addr.is_none() {
            set_balance_result.set(Some("Not connected".to_string()));
            return;
        }

        set_balance_result.set(Some("Fetching...".to_string()));
        spawn_local(async move {
            let provider = provider.unwrap();
            let addr = addr.unwrap();
            match provider.get_balance(addr).await {
                Ok(balance) => {
                    let eth_balance = balance.to::<u128>() as f64 / 1e18;
                    let result = format!("{:.6} ETH", eth_balance);
                    tracing::info!("My balance: {}", result);
                    set_balance_result.set(Some(result));
                }
                Err(e) => {
                    let err_msg = format!("Failed: {:?}", e);
                    tracing::error!("{}", err_msg);
                    set_balance_result.set(Some(err_msg));
                }
            }
        });
    };

    // Handler: Fetch Vitalik's Balance
    let handle_fetch_vitalik_balance = move |_| {
        // Read values before entering async context
        let provider = state.provider.get_untracked();

        if provider.is_none() {
            set_vitalik_balance_result.set(Some("Not connected".to_string()));
            return;
        }

        set_vitalik_balance_result.set(Some("Fetching...".to_string()));
        spawn_local(async move {
            let provider = provider.unwrap();
            // Vitalik's address
            let vitalik: Address = "0xd8dA6BF26964aF9D7eEd9e03E53415D37aA96045"
                .parse()
                .unwrap();

            match provider.get_balance(vitalik).await {
                Ok(balance) => {
                    let eth_balance = balance.to::<u128>() as f64 / 1e18;
                    let result = format!("{:.6} ETH", eth_balance);
                    tracing::info!("vitalik.eth balance: {}", result);
                    set_vitalik_balance_result.set(Some(result));
                }
                Err(e) => {
                    let err_msg = format!("Failed: {:?}", e);
                    tracing::error!("{}", err_msg);
                    set_vitalik_balance_result.set(Some(err_msg));
                }
            }
        });
    };

    // Handler: Fetch Block Number
    let handle_fetch_block_number = move |_| {
        // Read values before entering async context
        let provider = state.provider.get_untracked();

        if provider.is_none() {
            set_block_number_result.set(Some("Not connected".to_string()));
            return;
        }

        set_block_number_result.set(Some("Fetching...".to_string()));
        spawn_local(async move {
            let provider = provider.unwrap();
            match provider.get_block_number().await {
                Ok(block_num) => {
                    let result = format!("Block #{}", block_num);
                    tracing::info!("Current {}", result);
                    set_block_number_result.set(Some(result));
                }
                Err(e) => {
                    let err_msg = format!("Failed: {:?}", e);
                    tracing::error!("{}", err_msg);
                    set_block_number_result.set(Some(err_msg));
                }
            }
        });
    };

    // Handler: Send Transaction
    let handle_send_transaction = move |_| {
        // Read values before entering async context
        let provider = state.provider.get_untracked();
        let addr = state.address.get_untracked();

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
                    let tx_hash = *pending_tx.tx_hash();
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
        <Show when=move || state.is_connected()>
            <div
                class="rounded-2xl p-8 shadow-lg max-w-md w-full space-y-6 mt-6"
                style=move || format!(
                    "background: {}; transition: background 0.3s ease;",
                    card_bg.run(())
                )
            >
                // Account Info Section with ENS
                <div class="space-y-4">
                    <h2
                        class="text-2xl font-bold"
                        style=move || format!("color: {};", text_color.run(()))
                    >
                        "👤 Account Info"
                    </h2>

                    // ENS Avatar and Name display
                    <div class="flex items-center gap-4 p-4 rounded-lg" style="background: rgba(0,0,0,0.1);">
                        // Avatar with emoji fallback
                        {move || {
                            let avatar_url = ens_avatar_state.data.get();
                            let addr = state.address.get();

                            if let Some(url) = avatar_url {
                                // Handle IPFS URLs by converting to gateway
                                let display_url = if url.starts_with("ipfs://") {
                                    url.replace("ipfs://", "https://ipfs.io/ipfs/")
                                } else {
                                    url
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
                            {move || ens_name_state.data.get().map(|name| {
                                let formatted = format_ens(&name);
                                let title = formatted.clone();
                                view! {
                                    <p
                                        class="text-lg font-bold"
                                        style=move || format!("color: {};", text_color.run(()))
                                        title=title
                                    >
                                        {formatted}
                                    </p>
                                }
                            })}

                            // Address (truncated)
                            <p
                                class="text-sm font-mono opacity-70"
                                style=move || format!("color: {};", text_color.run(()))
                            >
                                {move || state.address.get().map(|addr| {
                                    let addr_str = format!("{:?}", addr);
                                    format!("{}...{}", &addr_str[..6], &addr_str[addr_str.len()-4..])
                                }).unwrap_or_default()}
                            </p>

                            // Chain ID
                            <p
                                class="text-xs opacity-50"
                                style=move || format!("color: {};", text_color.run(()))
                            >
                                {move || state.chain.get().map(|c| format!("Chain: {:?}", c)).unwrap_or_default()}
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
                        style=move || format!("color: {};", text_color.run(()))
                    >
                        "🔐 Wallet Signing"
                    </h2>

                    <div class="flex flex-col gap-2">
                        <button
                            class="px-4 py-2 rounded-lg font-medium text-sm"
                            style="background: var(--nk-colors-accentColor); color: var(--nk-colors-accentColorForeground);"
                            on:click=handle_personal_sign
                            disabled=move || state.is_connecting()
                        >
                            "Sign Message (personal_sign)"
                        </button>

                        {move || signature_result.get().map(|sig| view! {
                            <div
                                class="p-3 rounded-lg text-xs break-all"
                                style="background: rgba(0,0,0,0.1);"
                            >
                                <code style=move || format!("color: {};", text_color.run(()))>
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
                            disabled=move || state.is_connecting()
                        >
                            "Sign Typed Data (EIP-712)"
                        </button>

                        {move || typed_signature_result.get().map(|sig| view! {
                            <div
                                class="p-3 rounded-lg text-xs break-all"
                                style="background: rgba(0,0,0,0.1);"
                            >
                                <code style=move || format!("color: {};", text_color.run(()))>
                                    {sig}
                                </code>
                            </div>
                        })}
                    </div>
                </div>

                // RPC Read Section
                <div class="space-y-4 pt-4 border-t" style="border-color: rgba(128,128,128,0.2);">
                    <h2
                        class="text-2xl font-bold"
                        style=move || format!("color: {};", text_color.run(()))
                    >
                        "📡 RPC Read Operations"
                    </h2>

                    <div class="flex flex-col gap-2">
                        <button
                            class="px-4 py-2 rounded-lg font-medium text-sm"
                            style="background: var(--nk-colors-accentColor); color: var(--nk-colors-accentColorForeground);"
                            on:click=handle_fetch_my_balance
                            disabled=move || state.is_connecting()
                        >
                            "Get My Balance"
                        </button>

                        {move || balance_result.get().map(|result| view! {
                            <div
                                class="p-3 rounded-lg text-sm"
                                style="background: rgba(0,0,0,0.1);"
                            >
                                <span style=move || format!("color: {};", text_color.run(()))>
                                    {result}
                                </span>
                            </div>
                        })}
                    </div>

                    <div class="flex flex-col gap-2">
                        <button
                            class="px-4 py-2 rounded-lg font-medium text-sm"
                            style="background: var(--nk-colors-accentColor); color: var(--nk-colors-accentColorForeground);"
                            on:click=handle_fetch_vitalik_balance
                            disabled=move || state.is_connecting()
                        >
                            "Get vitalik.eth Balance"
                        </button>

                        {move || vitalik_balance_result.get().map(|result| view! {
                            <div
                                class="p-3 rounded-lg text-sm"
                                style="background: rgba(0,0,0,0.1);"
                            >
                                <span style=move || format!("color: {};", text_color.run(()))>
                                    {result}
                                </span>
                            </div>
                        })}
                    </div>

                    <div class="flex flex-col gap-2">
                        <button
                            class="px-4 py-2 rounded-lg font-medium text-sm"
                            style="background: var(--nk-colors-accentColor); color: var(--nk-colors-accentColorForeground);"
                            on:click=handle_fetch_block_number
                            disabled=move || state.is_connecting()
                        >
                            "Get Current Block Number"
                        </button>

                        {move || block_number_result.get().map(|result| view! {
                            <div
                                class="p-3 rounded-lg text-sm"
                                style="background: rgba(0,0,0,0.1);"
                            >
                                <span style=move || format!("color: {};", text_color.run(()))>
                                    {result}
                                </span>
                            </div>
                        })}
                    </div>

                    <div class="flex flex-col gap-2">
                        <button
                            class="px-4 py-2 rounded-lg font-medium text-sm"
                            style="background: var(--nk-colors-accentColor); color: var(--nk-colors-accentColorForeground);"
                            on:click=handle_send_transaction
                            disabled=move || state.is_connecting()
                        >
                            "Send 0.00001 xDAI on Gnosis Chain"
                        </button>

                        {move || send_tx_result.get().map(|result| view! {
                            <div
                                class="p-3 rounded-lg text-sm break-all"
                                style="background: rgba(0,0,0,0.1);"
                            >
                                <span style=move || format!("color: {};", text_color.run(()))>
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
