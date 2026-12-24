# Build the Hinoki browser runtime: cargo -> wasm32-unknown-unknown -> wasm-bindgen glue.
# Prerequisite: rustup target add wasm32-unknown-unknown
#               cargo install wasm-bindgen-cli --version 0.2.130
param([string]$OutDir = (Join-Path $PSScriptRoot "pkg"))
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$wasm = Join-Path $root "target\wasm32-unknown-unknown\release\hinoki.wasm"
Push-Location $root
try {
    cargo build --release --target wasm32-unknown-unknown --no-default-features
    if (-not (Get-Command wasm-bindgen -ErrorAction SilentlyContinue)) {
        throw "wasm-bindgen CLI not found. Install: cargo install wasm-bindgen-cli --version 0.2.130"
    }
    New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
    wasm-bindgen $wasm --target web --out-dir $OutDir --out-name hinoki
    Write-Host "Built $OutDir\hinoki.js + hinoki_bg.wasm"
    Write-Host "Serve the web/ folder (python web/serve.py) and open http://127.0.0.1:8000/"
} finally {
    Pop-Location
}
