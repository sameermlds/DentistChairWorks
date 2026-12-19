#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")"

export PATH="$HOME/.cargo/bin:$PATH"
echo "=== Chairbook — Building & Launching Local Sales Demo ==="

if [ ! -d "frontend/dist" ]; then
  echo "Building React production bundle..."
  (cd frontend && npm ci --no-audit --no-fund && npm run build)
fi

echo "Building Rust server binary..."
cargo build --release --bin chairbook-server

MODE="${CHAIRBOOK_MODE:-demo}"
PORT="${CHAIRBOOK_PORT:-8080}"
HOST="${CHAIRBOOK_HOST:-127.0.0.1}"
DATA_DIR="${CHAIRBOOK_DATA_DIR:-./data}"

echo "Launching Chairbook (${MODE}) on http://${HOST}:${PORT}"
echo "Demo password for all fictional role accounts: Chairbook@2026"
exec ./target/release/chairbook-server \
  --host "$HOST" \
  --port "$PORT" \
  --mode "$MODE" \
  --data-dir "$DATA_DIR" \
  --frontend-dist "./frontend/dist"
