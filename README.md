# Vale

A multi-chain desktop wallet. The cryptography and transaction signing live in a small C++20 core, and the app on top is written in Rust with egui.

Create a new wallet or import an existing one, then hold, send and receive coins on 16 networks from one window. Keys are encrypted on disk and never leave your computer.

![Portfolio](docs/portfolio.png)

## Features

- Create a wallet with a 12-word BIP39 phrase, back it up and confirm the backup.
- Import a recovery phrase (12 to 24 words, with an optional passphrase) or a single private key.
- Use several wallets side by side and switch between them from the top bar.
- See your portfolio value over 1D, 1W, 1M, 1Y or all time. Hover the chart to scrub through it.
- Browse holdings, allocation, per-asset price charts and activity across every network.
- Send in three steps: address and amount (in coin or USD), live fee tiers, then a review screen.
- Receive with a QR code, a copyable address and a warning about which network to use.
- Keep everything in an encrypted vault: Argon2id (64 MiB, 3 passes) and XChaCha20-Poly1305.
- Change the password, reveal a phrase or key, lock the app or erase everything from Settings.

## Networks

| Family | Networks | Derivation |
| --- | --- | --- |
| UTXO | Bitcoin, Litecoin (native segwit), Dogecoin, Bitcoin Cash, Dash | BIP84 / BIP44 |
| EVM | Ethereum, BNB Smart Chain, Polygon, Arbitrum, Optimism, Base, Avalanche C-Chain | `m/44'/60'/0'/0/i` |
| Solana | Solana, including SPL tokens | `m/44'/501'/i'/0'` |
| Tron | Tron, including TRC-20 tokens | `m/44'/195'/0'/0/i` |
| Cosmos | Cosmos Hub, Osmosis | `m/44'/118'/0'/0/i` |

Tokens include USDT, USDC, DAI, WBTC, LINK, UNI, SHIB, PEPE, ARB and OP on the chains where they live. There are 39 assets in total. Each token contract was checked on-chain.

The paths match the defaults of MetaMask (EVM), Phantom (Solana), Keplr (Cosmos) and BIP84 Bitcoin wallets, so an imported phrase shows the same addresses there.

## How it's built

```
core/     C++20 library: keys, derivation, addresses, signing, tx building, vault crypto
bridge/   cxx bridge that compiles the core and exposes it to Rust (crate vale-core)
app/      Rust desktop app: egui UI, networking, sync, prices
```

**Core (C++).** The core implements BIP32, BIP39, BIP44/84 and SLIP-10 (ed25519), along with base58, bech32/bech32m, CashAddr, RLP and protobuf. It also covers:

- BIP143 and legacy sighash, plus the BCH fork id.
- EIP-155 and EIP-1559 transactions.
- Solana message compilation and associated token accounts.
- Tron transaction verification.
- Cosmos `SIGN_MODE_DIRECT`.

ECDSA uses [libsecp256k1](https://github.com/bitcoin-core/secp256k1) and grinds for low-R signatures like Bitcoin Core does. Ed25519, Argon2id and XChaCha20-Poly1305 come from [Monocypher](https://monocypher.org). SHA-256, RIPEMD-160 and Keccak are implemented in the core. Secrets are wiped when they go out of scope.

**App (Rust).** The UI is drawn with egui and runs on its own thread. A tokio worker handles all network traffic and sends results back over a channel:

| Data | Source |
| --- | --- |
| UTXO chains | Electrum servers over TLS (balance, history, fees, broadcast) |
| EVM chains | JSON-RPC, with Blockscout for history |
| Solana | JSON-RPC |
| Tron | TronGrid |
| Cosmos chains | LCD REST |
| Prices and charts | CoinGecko |

Nothing that leaves the machine contains key material. The app sends only addresses and signed transactions.

## Install

Download the [latest build](https://github.com/x7/vale-wallet/releases/latest).

- **Windows:** unpack `vale-windows.zip` and run `vale.exe`.
- **macOS:** unpack `vale-macos.zip` and move `Vale.app` to Applications. It runs on Apple silicon and Intel. The app isn't notarized, so macOS will ask you to allow it in Privacy & Security the first time.
- **Linux (x86-64):** unpack `vale-linux.tar.gz` and run `vale`, or `install.sh` to add it to your app menu.

## Building

You need Rust 1.85 or newer and a C++20 compiler (GCC 11+, Clang 14+ or Visual Studio 2022). The core is compiled by `cc` during the Rust build, so CMake isn't required for the app.

```sh
cargo run --release -p vale
```

On Linux, egui also needs the usual X11/Wayland development packages (`libxkbcommon`, `libgl`).

The vault lives at `~/.local/share/vale/vault.vale` on Linux, `%AppData%\vale\vault.vale` on Windows and `~/Library/Application Support/vale/vault.vale` on macOS. To keep a separate vault for testing, set `VALE_HOME`:

```sh
VALE_HOME=/tmp/vale-test cargo run -p vale
```

## Tests

The core has its own test suite. It checks addresses for every network against reference wallets, and checks exact signed transactions for ETH, BSC, BTC, DOGE and Solana byte for byte:

```sh
cd core
cmake -S . -B build -DCMAKE_BUILD_TYPE=Release
cmake --build build -j
./build/vale_tests
```

App-side unit tests:

```sh
cargo test -p vale
```

## Screenshots

| | |
| --- | --- |
| ![Asset](docs/asset.png) | ![Send](docs/send.png) |
| ![Receive](docs/receive.png) | ![Welcome](docs/welcome.png) |
