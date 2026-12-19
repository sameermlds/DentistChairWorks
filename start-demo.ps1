$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot

Write-Host "=== Chairbook — Building & Launching Local Sales Demo ===" -ForegroundColor Cyan

if (-not (Test-Path "frontend/dist")) {
    Write-Host "Building React production bundle..."
    Push-Location frontend
    npm ci --no-audit --no-fund
    npm run build
    Pop-Location
}

Write-Host "Building Rust server binary..."
cargo build --release --bin chairbook-server

$env:CHAIRBOOK_MODE = if ($env:CHAIRBOOK_MODE) { $env:CHAIRBOOK_MODE } else { "demo" }
$env:CHAIRBOOK_HOST = if ($env:CHAIRBOOK_HOST) { $env:CHAIRBOOK_HOST } else { "127.0.0.1" }
$env:CHAIRBOOK_PORT = if ($env:CHAIRBOOK_PORT) { $env:CHAIRBOOK_PORT } else { "8080" }
$env:CHAIRBOOK_DATA_DIR = if ($env:CHAIRBOOK_DATA_DIR) { $env:CHAIRBOOK_DATA_DIR } else { ".\data" }

Write-Host "Launching Chairbook ($env:CHAIRBOOK_MODE) on http://$($env:CHAIRBOOK_HOST):$($env:CHAIRBOOK_PORT)"
Write-Host "Demo password for all fictional role accounts: Chairbook@2026"
.\target\release\chairbook-server.exe `
  --host $env:CHAIRBOOK_HOST `
  --port $env:CHAIRBOOK_PORT `
  --mode $env:CHAIRBOOK_MODE `
  --data-dir $env:CHAIRBOOK_DATA_DIR `
  --frontend-dist ".\frontend\dist"
