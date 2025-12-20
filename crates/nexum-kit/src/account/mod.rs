pub mod account_connector;
pub mod connector;
pub mod eip6963;
pub mod connectors;

// AccountConnector exports (primary API)
pub use account_connector::{
    AccountConnector,
    AccountConnectorExt,
    AccountConnectorEvents,
    ConnectorMetadata,
    DownloadUrls,
    ConnectionMethod,
    parse_chain_id,
};

// Connector implementations
pub use connectors::MetaMaskConnector;

// Utility exports
pub use connector::get_injected_provider;
pub use eip6963::{setup_eip6963_discovery, EIP6963Provider, EIP6963ProviderInfo};
