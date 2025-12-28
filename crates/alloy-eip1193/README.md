# alloy-eip1193

[EIP-1193] provider implementation for [Alloy] in WASM environments.

[EIP-1193]: https://eips.ethereum.org/EIPS/eip-1193
[Alloy]: https://github.com/alloy-rs/alloy

## Usage

```rust
use alloy::providers::ProviderBuilder;
use alloy_eip1193::{Eip1193Layer, Eip1193};

// Hybrid mode: reads via RPC, transactions via wallet
let provider = ProviderBuilder::new()
    .layer(Eip1193Layer::from_window()?)
    .connect_http("https://eth.merkle.io".parse()?);

let accounts = provider.request_accounts().await?;
provider.send_transaction(tx).await?;
```

## Components

- **`Eip1193Transport`** - Tower Service for JSON-RPC via `window.ethereum`
- **`Eip1193Layer`** - Provider layer routing transactions through the wallet
- **`Eip1193Signer`** - Message signing (`personal_sign`, `eth_signTypedData_v4`)
- **`Eip1193`** - Extension trait for `eth_requestAccounts`, `eth_accounts`

## Build

WASM-only:

```bash
cargo build --target wasm32-unknown-unknown
```
