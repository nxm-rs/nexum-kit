# alloy-eip1193

[EIP-1193] provider for [Alloy] in WASM environments.

[EIP-1193]: https://eips.ethereum.org/EIPS/eip-1193
[Alloy]: https://github.com/alloy-rs/alloy

## Usage

```rust
use alloy::providers::ProviderBuilder;
use alloy_eip1193::Eip1193;

// Hybrid mode: reads via RPC, transactions via wallet
let provider = ProviderBuilder::new()
    .layer(Eip1193::from_window()?)
    .connect_http("https://eth.merkle.io".parse()?);

// Full EIP-1193 mode
let provider = ProviderBuilder::new()
    .connect(Eip1193::from_window()?);

// Message signing with shared state
let eip1193 = Eip1193::from_window()?;
eip1193.set_address(address);    // Set from wallet events
eip1193.set_chain_id(chain_id);  // Set from wallet events
let signer = eip1193.signer()?;  // Returns error if not set
let signature = signer.sign_message(b"hello").await?;
```

## Components

- **`Eip1193`** - Core provider wrapping `window.ethereum`
- **`Eip1193Signer`** - Message signing (`personal_sign`, `eth_signTypedData_v4`)
- **`Eip1193Provider`** - Provider layer for hybrid mode
- **`Eip1193Ext`** - Extension trait for `eth_requestAccounts`

## Build

WASM-only:

```bash
cargo build --target wasm32-unknown-unknown
```
