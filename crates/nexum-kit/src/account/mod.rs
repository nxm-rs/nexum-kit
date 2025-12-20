pub mod account_connector;
pub mod alloy_provider;
pub mod connector;
pub mod connectors;
pub mod eip6963;
pub mod eips;

// Core trait exports
pub use alloy_provider::IntoAlloyProvider;
pub use account_connector::{
    AccountConnector,
    ConnectorMetadata,
    ConnectionLifecycle,
    ConnectorId,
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
pub use connectors::{Eip1193Connector, MetaMaskConnector};

// Utility exports
pub use connector::get_injected_provider;
pub use eip6963::{setup_eip6963_discovery, EIP6963Provider, EIP6963ProviderInfo};
