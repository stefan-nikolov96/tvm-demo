#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p .tools
cd .tools
curl -fsSL https://github.com/teevm/teevm/releases/download/v0.5.0/teevm-cli-v0.5.0.tar.gz -o teevm-cli-v0.5.0.tar.gz
echo 'ac6efca4322800c3886089ddff2b48110cfae72d63dc99614f4920e3b84c85b3  teevm-cli-v0.5.0.tar.gz' | sha256sum -c -
tar -xzf teevm-cli-v0.5.0.tar.gz teevm-cli-v0.5.0/share/teevm/teevm_cli.wasm
curl -fsSL https://github.com/dfinity/pocketic/releases/download/16.1.0/pocket-ic-x86_64-linux.gz -o pocket-ic.gz
echo '131219d90dcf9bf6f3ed8ee02d8f55504ea24a6db382f5680675b7bd6b7ed3bf  pocket-ic.gz' | sha256sum -c -
gzip -dc pocket-ic.gz > pocket-ic
chmod +x pocket-ic
curl -fsSL https://github.com/bytecodealliance/wasmtime/releases/download/v52.0.1/wasmtime-v52.0.1-x86_64-linux.tar.xz -o wasmtime-linux.tar.xz
echo 'd9ba28a44c5eef07c6ca9290264433087895a601aef48ba7ea37d92922fdca9b  wasmtime-linux.tar.xz' | sha256sum -c -
tar -xf wasmtime-linux.tar.xz wasmtime-v52.0.1-x86_64-linux/wasmtime
./pocket-ic --version
./wasmtime-v52.0.1-x86_64-linux/wasmtime --version
