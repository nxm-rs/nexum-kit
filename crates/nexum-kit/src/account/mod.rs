pub mod account_connector;
pub mod alloy_provider;
pub mod connectors;
pub mod injected;
pub mod eip6963;
pub mod eips;

// Core trait exports
pub use alloy_provider::IntoAlloyProvider;
pub use account_connector::{
    AccountConnector,
    ConnectorMetadata,
    ConnectionLifecycle,
    ConnectorEvents,
    ConnectorInfo,
    ConnectInfo,
    DisconnectInfo,
    DownloadUrls,
    ConnectionMethod,
};

// EIP trait exports
pub use eips::{
    Eip3326SwitchChain,
    Eip3085AddChain,
    SwitchOrAddChain,
};

// Connector implementations
pub use connectors::{Eip1193Connector, Eip1193Events, InjectedProvider, MetaMaskConnector};

// Utility exports
pub use injected::get_injected_provider;
pub use eip6963::{setup_eip6963_discovery, EIP6963Provider, EIP6963ProviderInfo};
