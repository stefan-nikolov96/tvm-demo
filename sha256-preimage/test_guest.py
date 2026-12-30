"""Run the compiled teeVM guest locally. Requires Python 3 and Wasmtime."""

import hashlib
import shutil
import subprocess
from pathlib import Path

root = Path(__file__).resolve().parent
wasmtime = shutil.which("wasmtime") or next(
    (root.parent / ".tools").glob("wasmtime-*/wasmtime.exe"), None
)
if not wasmtime:
    raise SystemExit("Install Wasmtime and add it to PATH to run the local test.")

sample = (root / "sample.bin").read_bytes()
if sample != b"abc":
    raise SystemExit("Expected sample.bin to contain exactly the three bytes abc.")

cases = [sample, b"", b"abc\n", bytes(range(256)), b"a" * 1_000_000]
cases += [b"x" * n for n in (55, 56, 63, 64, 65, 8191, 8192, 8193)]
for data in cases:
    digest = subprocess.check_output(
        [wasmtime, "run", "-C", "cache=n", root / "sha256-preimage.wasm"], input=data
    )
    if digest != hashlib.sha256(data).digest():
        raise SystemExit(f"Wrong digest for {len(data)} bytes of input")

print(f"SHA-256(abc) = {hashlib.sha256(sample).hexdigest()}")
print(f"Passed all {len(cases)} local WASI tests.")
