pub mod account_connector;
pub mod connector;
pub mod connectors;
pub mod eip6963;
pub mod eips;

// AccountConnector exports (primary API)
pub use account_connector::{
    AccountConnector,
    ConnectorMetadata,
    DownloadUrls,
    ConnectionMethod,
};

// EIP trait exports
pub use eips::{
    Eip1193Provider, Eip1193ProviderExt, Eip1193Events,
    Eip3326SwitchChain,
    Eip3085AddChain, SwitchOrAddChain,
};

// Connector implementations
pub use connectors::MetaMaskConnector;

// Utility exports
pub use connector::get_injected_provider;
pub use eip6963::{setup_eip6963_discovery, EIP6963Provider, EIP6963ProviderInfo};
