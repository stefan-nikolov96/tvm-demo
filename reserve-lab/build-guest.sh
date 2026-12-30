#!/usr/bin/env bash
set -euo pipefail
export RESERVE_BANK_PUBLIC_KEY="$PWD/artifacts/bank.pub"
cargo build --frozen --release --quiet --target wasm32-wasip1 -p reserve-verifier
cp "$CARGO_TARGET_DIR/wasm32-wasip1/release/reserve-verifier.wasm" artifacts/
"$WASMTIME" run -C cache=n -S http=y --env HOME=/ --dir artifacts::. "$TEEVM_CLI" -- check --wasm reserve-verifier.wasm | tee artifacts/guest-check.txt
