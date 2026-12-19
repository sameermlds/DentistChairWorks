#!/bin/sh
set -eu

PORT_VAL="${PORT:-${CHAIRBOOK_PORT:-8080}}"
HOST_VAL="${CHAIRBOOK_HOST:-0.0.0.0}"
MODE_VAL="${CHAIRBOOK_MODE:-demo}"
DATA_DIR="${CHAIRBOOK_DATA_DIR:-/app/data}"
SEED_DIR="/opt/chairbook/demo-seed"

mkdir -p "$DATA_DIR/attachments" "$DATA_DIR/backups"

# On fresh ephemeral cloud boots, seed the sanitized Day 1 + Day 2 live demo snapshot
if [ ! -f "$DATA_DIR/chairbook.db" ] && [ "$MODE_VAL" = "demo" ] && [ -f "$SEED_DIR/chairbook.db" ]; then
  echo "Initializing demo database from $SEED_DIR..."
  cp "$SEED_DIR/chairbook.db" "$DATA_DIR/chairbook.db"
  if [ -d "$SEED_DIR/attachments" ]; then
    cp -rn "$SEED_DIR/attachments/." "$DATA_DIR/attachments/" 2>/dev/null || cp -r "$SEED_DIR/attachments/." "$DATA_DIR/attachments/"
  fi
fi

exec /app/chairbook-server \
  --host "$HOST_VAL" \
  --port "$PORT_VAL" \
  --mode "$MODE_VAL" \
  --data-dir "$DATA_DIR" \
  --frontend-dist /app/frontend/dist
