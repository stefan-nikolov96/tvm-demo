# ReserveLab

Three Rust canisters simulate a bank, an issuer and a customer's wallet on a
local [PocketIC](https://docs.rs/pocket-ic/latest/pocket_ic/) network. A
fourth Rust program is a WASI guest that validates a signed bank statement
and calculates the amount available to back tokens. There is no auditor
canister. All amounts use integer US cents. One tUSD represents one simulated
US dollar.

## Replay the evidence

Complete the [one-time setup](#tooling) first. From the repository root,
run `bash reserve-lab/run.sh history` on Linux or use PowerShell with Ubuntu in WSL.

```powershell
cd .\reserve-lab
.\reserve.cmd history
```

The history command uses [included samples](samples/) until you run a
simulation, then reads local snapshots from `artifacts/`. It verifies both signatures
on each saved snapshot and checks the certificate at the **signed observation
time**. It reports an authentic shortfall as a shortfall. No private keys,
ICP identity, mainnet access or paid calls are required.

| Saved snapshot | Supply | Eligible backing | Expected result |
|---|---:|---:|---|
| [Initial mint](samples/initial.json) | 1,000 tUSD | $1,000 | Backed |
| [Bank freeze](samples/frozen.json) | 1,000 tUSD | $700 | $300 shortfall |
| [After settlement and second mint](samples/evidence.json) | 700 tUSD | $700 | Backed |

Use `.\reserve.cmd verify` for the final snapshot checked against the
**current clock**. It fails once the 15-minute certificate expires. A valid
snapshot describes the observed supply. An offline verifier cannot discover
subsequent deposits, withdrawals, freezes or newly issued certificates.

Use `.\reserve.cmd simulate` to build and run the complete scenario again.
It replaces the contents of the generated snapshots with a new run, including
fresh local signing keys, canister binaries, the WASI guest and its program
identifier. Copy the entire `artifacts` directory first to keep a previous run.
This command includes the current-clock check. Linux users can run
`bash run.sh history`, `bash run.sh verify` or `bash run.sh simulate`.

## What is verified

1. The [bank](bank/src/lib.rs) starts the wallet with $2,500 in simulated
   checking and has $100 of restricted cash in the reserve account. The
   wallet deposits $1,000. The bank issues a signed, recipient-specific receipt.
   The bank operator alone can obtain the detailed reserve statement.
2. The [WASI guest](verifier/src/main.rs) reads the statement, checks the
   bank signature against a public key embedded at build time, then subtracts
   restricted cash. Its output omits the private cash breakdown. A local
   harness signs the exact stdout bytes and calls the bank's `publish`.
   The public method `proof_of_reserves` returns the signed capacity.
3. The [issuer](issuer/src/lib.rs) checks the deposit, caller, revision,
   certificate, expiry, outstanding redemption claims and current token
   supply. It consumes the receipt and credits the ledger in one message
   without an intervening asynchronous call. A burn creates a retryable
   payment ID. The bank honors each withdrawal ID once, only from the issuer.
4. The [user](user/src/lib.rs) retrieves the bank certificate and issuer's
   signed supply independently. The issuer binds its supply statement to the
   exact certificate signature. The [shared verifier](protocol/src/lib.rs)
   checks both signatures, deployment IDs, policy, timestamps, revision and
   payout accounting. The effective limit equals eligible cash less burned
   amounts that had yet to be paid at the reserve snapshot.
5. The [offline replay](demo/src/main.rs) also calls the official teeVM CLI's
   `verify run` on both Ed25519 signatures. It reads [local trust settings](samples/trust.json)
   and signed evidence directly. The [summary](samples/report.json) is
   for display only. Keep an independently trusted copy of the public keys
   when sharing evidence. Anyone who can replace both the trust settings
   and evidence can substitute their own simulation.

The scenario also tests unauthorized withdrawals, an invalid bank signature,
tampered receipts and certificates, a mismatched supply statement, an expired
certificate, a second mint exceeding the cap, two concurrent requests using
one receipt, an interrupted payout, a repeated settlement and a token transfer.
The clock advances 901 seconds in the simulation to exercise expiry.

## Trust and limits

The guest runs locally in Wasmtime and passes [teeVM's offline
check](samples/guest-check.txt). The test signer can sign arbitrary
bytes. There is **no mainnet attestation** binding that key to the guest.
The local operator sees the synthetic statements. To use real teeVM, pin
the expected immutable guest VK and verify the attested program key with
`teevm verify public-keys` before trusting run signatures, following the
[teeVM guide](https://tvm.run/getting-started). Issuer supply still needs its
own trusted source.

The bank is assumed truthful. Signed records cannot establish that real
funds exist or that the bank has disclosed all obligations. Bank mutations
invalidate the published certificate, but an in-flight call can still see an
earlier snapshot. Production would require reservation or settlement controls
across canisters. This test ledger uses volatile state, locally generated
test keys and a small custom transfer API. It does not implement ICRC,
upgrade persistence or production custody. Use synthetic data only.

## Tooling

The scripts use the teeVM CLI
v0.5.0 component under `../.tools`, PocketIC 16.1.0, Wasmtime 52.0.1 and
Rust 1.101.0. Cargo uses `--frozen` and Linux build output under
`~/.cache/teevm-reserve-lab/target`. The simulation uses loopback for
PocketIC. The replay starts no server. To prepare an x86-64 Ubuntu
environment with rustup, curl and build-essential installed, run the following
once with network access from this directory.

```bash
rustup toolchain install 1.101.0 --profile minimal --target wasm32-unknown-unknown,wasm32-wasip1
cargo +1.101.0 fetch --locked
bash install-tools.sh
bash run.sh history
bash run.sh simulate
```
