# NexumKit SIWE Example

Production-ready Sign-In with Ethereum (SIWE) example using:
- **Frontend**: Leptos + NexumKit with `HttpSiweBackend`
- **Backend**: Axum with session management
- **Verification**: `alloy-siwe` for server-side signature verification
- **Build**: `cargo-leptos` for unified SSR + CSR builds

## Running the Example

### Development Mode (with hot-reload)

```bash
cd examples/with-siwe
cargo leptos watch
```

This builds both the server and WASM client, starts the server at `http://localhost:3001`, and watches for changes.

### Production Build

```bash
cd examples/with-siwe
cargo leptos build --release
./target/release/nexum-kit-siwe-example
```

### Open in Browser

Navigate to `http://localhost:3001` and:
1. Click "Connect Wallet" to connect MetaMask
2. Sign the SIWE message when prompted
3. You're now authenticated!

## API Endpoints

| Method | Endpoint | Description |
|--------|----------|-------------|
| GET | `/api/auth/nonce` | Get a fresh nonce for signing |
| POST | `/api/auth/verify` | Verify SIWE signature and create session |
| POST | `/api/auth/signout` | Sign out and clear session |
| GET | `/api/auth/me` | Get current authentication status |

## Architecture

```
┌─────────────────────────────────────────────────────────────┐
│                        Browser                               │
│  ┌────────────────────────────────────────────────────────┐ │
│  │  NexumKit + AuthenticationProvider                      │ │
│  │  ┌──────────────────┐  ┌─────────────────────────────┐ │ │
│  │  │  ConnectButton   │  │  HttpSiweBackend            │ │ │
│  │  │  ConnectModal    │  │  - GET /api/auth/nonce      │ │ │
│  │  │  AccountModal    │  │  - POST /api/auth/verify    │ │ │
│  │  └──────────────────┘  │  - POST /api/auth/signout   │ │ │
│  │                        └─────────────────────────────┘ │ │
│  └────────────────────────────────────────────────────────┘ │
└─────────────────────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────┐
│                     Axum Server                              │
│  ┌────────────────────────────────────────────────────────┐ │
│  │  Auth Router (/api/auth/*)                              │ │
│  │  ┌──────────────┐  ┌──────────────┐  ┌──────────────┐  │ │
│  │  │ nonce_handler│  │verify_handler│  │signout_handler│ │ │
│  │  │ - Generate   │  │ - Parse msg  │  │ - Clear      │  │ │
│  │  │   nonce      │  │ - Verify sig │  │   session    │  │ │
│  │  │ - Store in   │  │ - Create     │  │              │  │ │
│  │  │   session    │  │   session    │  │              │  │ │
│  │  └──────────────┘  └──────────────┘  └──────────────┘  │ │
│  └────────────────────────────────────────────────────────┘ │
│  ┌────────────────────────────────────────────────────────┐ │
│  │  tower-sessions (MemoryStore)                           │ │
│  └────────────────────────────────────────────────────────┘ │
│  ┌────────────────────────────────────────────────────────┐ │
│  │  Leptos SSR (renders App on first load)                 │ │
│  └────────────────────────────────────────────────────────┘ │
└─────────────────────────────────────────────────────────────┘
```

## Production Considerations

1. **Session Storage**: Replace `MemoryStore` with Redis or a database
2. **HTTPS**: Enable secure cookies with `with_secure(true)`
3. **CORS**: Configure allowed origins instead of `Any`
4. **Domain Verification**: Set the correct domain in `SiweState`
5. **Rate Limiting**: Add rate limiting to auth endpoints
