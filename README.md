# teeVM Rust workspace

## ReserveLab

The bank, issuer and user wallet run as separate canisters on PocketIC.
The issuer uses the bank's reserve certificate to limit minting. The wallet
uses the same certificate to check whether reserves cover the token supply.

```mermaid
sequenceDiagram
    participant U as User wallet
    participant B as Bank
    participant V as Local verifier
    participant I as Issuer

    U->>B: Deposit simulated USD
    B-->>U: Signed deposit receipt
    V->>B: Request private reserve statement
    B-->>V: Signed balances and restrictions
    V->>V: Verify bank signature and subtract restricted cash
    V->>B: Publish signed reserve certificate

    U->>I: Request mint with deposit receipt
    I->>B: Fetch proof_of_reserves
    B-->>I: Reserve certificate
    I->>I: Check unused receipt, expiry and mint limit
    I-->>U: Credit tUSD or reject request

    U->>B: Fetch proof_of_reserves
    B-->>U: Reserve certificate
    U->>I: Request signed supply
    I-->>U: Supply bound to the same certificate
    U->>U: Verify both signatures and check backing
```

The local verifier runs the Rust guest in Wasmtime and signs its output
with a test key. The simulation does not obtain a teeVM mainnet attestation.

[Set up ReserveLab](reserve-lab/README.md#tooling) on Linux or Ubuntu in WSL,
then run these commands from the repository root.

```bash
bash reserve-lab/run.sh history   # Verify the included snapshots offline
bash reserve-lab/run.sh simulate  # Run all three canisters locally
```

## SHA-256 preimage

With Python 3 and Wasmtime on PATH, run `python sha256-preimage/test_guest.py`
to check the [SHA-256 guest](sha256-preimage/README.md) against 13 test cases.

- [Rust source](sha256-preimage/src/main.rs)
- [Validated WASI binary](sha256-preimage/sha256-preimage.wasm)
- [Sample input](sha256-preimage/sample.bin)

## Rebuild the SHA-256 guest

With Rust installed, run these commands in PowerShell from this folder.

```powershell
rustup target add wasm32-wasip1
cargo build --release --locked --target wasm32-wasip1 -p sha256-preimage
Copy-Item .\target\wasm32-wasip1\release\sha256-preimage.wasm .\sha256-preimage\
```
