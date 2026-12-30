# Prove one Ethereum USDC transfer

This Rust program verifies a [500 USDC transfer](https://etherscan.io/tx/0xd9da541cc32819f6403eced218552b405534fe402fbe082bafacbfb58a0ade62)
at transaction index **70** in [Ethereum block 22,000,000](https://etherscan.io/block/22000000).
The WASM file embeds all the evidence. It takes no input and runs offline.

```sh
wasmtime usdc-proof.wasm
```

Expected output

```text
Verified 500 USDC from 0x3916BCD864C818185f417B8296C6cde0A508Cf13 to 0x1882B59d894055c87C18F89CdC5E5D86fFf2f670
Ethereum block 22000000, index 70, transaction 0xd9da541cc32819f6403eced218552b405534fe402fbe082bafacbfb58a0ade62
```

## What the proof establishes

The [verifier](src/main.rs) trusts one hardcoded Ethereum block hash. It checks
the Keccak-256 hash of the [RLP header](proof/header.hex) before reading the
two roots from that header. It does not independently verify chain finality.

| [Ethereum trie](https://ethereum.org/developers/docs/data-structures-and-encoding/patricia-merkle-trie/) | Root in the trusted header | Check at index 70 |
|---|---|---|
| [Transactions](proof/transaction.hex) | `0xb9bd250380e74337fe4dd49a9ae8f29d616f63a5625560b3fd8776f2decfafd5` | The included transaction hashes to the expected ID. |
| [Receipts](proof/receipt.hex) | `0x42bafdbe9649198725a2b133382859199a2f853103f18b304dcc54b5afe3fb20` | Execution succeeded and the USDC contract emitted the expected transfer. |

Ethereum receipts omit the transaction hash. Checking both paths at the same
index ties the event to this transaction. Each proof file contains three
hex-encoded RLP nodes, one per line from root to leaf. The verifier checks the
token address, event signature, sender, recipient and 500,000,000 base units.
It exits with an error on failure. It never authorizes or sends funds.

## Run from source

```sh
cargo run --locked --release
cargo test --locked
```

To rebuild and validate the [teeVM](https://tvm.run/getting-started) guest locally,
use Rust, Wasmtime and the teeVM CLI.

```sh
rustup target add wasm32-wasip1
cargo build --locked --release --target wasm32-wasip1
wasmtime target/wasm32-wasip1/release/usdc-proof.wasm
teevm check --wasm target/wasm32-wasip1/release/usdc-proof.wasm
```

The offline check validates the module. No teeVM deployment or attestation is involved.
