@echo off
setlocal
cd /d "%~dp0" || exit /b 1
set "RUSTUP_HOME=%CD%\.tools\rustup-home"
set "CARGO_HOME=%CD%\.tools\cargo-home"
set "CARGO_TARGET_DIR=%CD%\target"
set "GUEST=sha256-preimage"
set "WASM=%GUEST%\%GUEST%.wasm"
set "RUNTIME=.tools\wasmtime-v52.0.1-x86_64-windows\wasmtime.exe"
set "CLI=.tools\teevm-cli-v0.5.0\share\teevm\teevm_cli.wasm"

.tools\rustup.exe run stable-x86_64-pc-windows-gnu cargo build --frozen --release --target wasm32-wasip1 -p %GUEST% || exit /b 1
copy /b /y "target\wasm32-wasip1\release\%GUEST%.wasm" "%WASM%" >nul || exit /b 1
python "%GUEST%\test_guest.py" || exit /b 1
"%RUNTIME%" run -C cache=n -S http=y --dir %GUEST%::. "%CLI%" -- check --wasm %GUEST%.wasm || exit /b 1
