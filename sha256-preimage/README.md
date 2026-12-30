# SHA-256 preimage guest for teeVM

The guest reads the exact bytes on stdin and writes the 32 raw bytes of
SHA-256(stdin) to stdout. This follows the
[teeVM example](https://tvm.run/getting-started) using RustCrypto's `sha2` crate.
The caller supplies the preimage. A verifier can compare the signed digest
with a target agreed on before the run. The digest alone identifies no player.

## Try it locally

Run this command from this directory. The test uses Python 3 and Wasmtime
on PATH or the copy in the workspace's `.tools` directory.

```powershell
python .\test_guest.py
```

The test runs the compiled guest on 13 inputs and compares every output byte
with Python's hashlib. The included sample.bin is exactly `abc` with no newline.
Its expected digest in hex is
`ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad`.

See the [rebuild instructions](../README.md#rebuild-the-sha-256-guest).
The optional [Windows script](../check.cmd) assumes a local Rust toolchain,
Wasmtime and the teeVM CLI under `.tools`.

## Run on teeVM

Use the [official CLI setup](https://tvm.run/getting-started) with a funded
ICP identity. Replace `teevm` after `--identity` with your identity name. The first two
commands are offline. The supplied binary's VK is
`b31369f9c22a30acde77f8282f7729d8039eb6ea4c391ec8d8a56e1841b19406`.
Rebuilding can change it.

```powershell
teevm check --wasm sha256-preimage.wasm
$vk = teevm vk --wasm sha256-preimage.wasm
```

Deployment and execution incur charges. Deploy once, confirm the returned
VK matches the local VK, then run with the sample. The CLI verifies the
signature and checks the output against the specified digest.

```powershell
teevm --identity teevm deploy --wasm sha256-preimage.wasm
teevm --identity teevm run --vk $vk --input sample.bin --expected-stdout ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad
```

Use test data. A public digest can reveal a guessable input. As the teeVM
guide warns, never use this guest's signing keys to secure funds.
