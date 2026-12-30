#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
export RUSTUP_TOOLCHAIN=1.101.0
export CARGO_TARGET_DIR="$HOME/.cache/teevm-reserve-lab/target"
export POCKET_IC_BIN="$PWD/../.tools/pocket-ic"
export WASMTIME="$PWD/../.tools/wasmtime-v52.0.1-x86_64-linux/wasmtime"
export TEEVM_CLI="$PWD/../.tools/teevm-cli-v0.5.0/share/teevm/teevm_cli.wasm"
export CARGO_NET_OFFLINE=true
export NO_PROXY=localhost,127.0.0.1
mkdir -p artifacts
cargo build --frozen --quiet -p reserve-demo
demo="$CARGO_TARGET_DIR/debug/reserve-demo"
case "${1:-simulate}" in
  simulate)
    cargo build --frozen --quiet --release --target wasm32-unknown-unknown -p reserve-bank -p reserve-issuer -p reserve-user
    cp "$CARGO_TARGET_DIR"/wasm32-unknown-unknown/release/reserve_{bank,issuer,user}.wasm artifacts/
    "$demo" simulate
    "$demo" verify
    ;;
  verify|history) "$demo" "$1";;
  *) echo 'Usage: bash run.sh [simulate|verify|history]' >&2; exit 2;;
esac
