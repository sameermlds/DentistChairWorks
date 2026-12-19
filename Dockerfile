# Multi-stage production build for Chairbook public demo (React + Vite + Rust Axum + SQLite)

# 1. Build React frontend bundle
FROM node:22-alpine AS frontend-builder
WORKDIR /build/frontend
COPY frontend/package.json frontend/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY frontend/ ./
RUN npm run build

# 2. Build Rust server release binary (Debian Bookworm matches runtime glibc)
FROM rust:1-bookworm AS backend-builder
WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY backend/ ./backend/
COPY tools/ ./tools/
RUN cargo build --release --bin chairbook-server

# 3. Minimal runtime image
FROM debian:bookworm-slim AS runtime
RUN apt-get update \
  && apt-get install -y --no-install-recommends ca-certificates \
  && rm -rf /var/lib/apt/lists/* \
  && useradd -m -u 10001 chairbook

WORKDIR /app
COPY --from=backend-builder /build/target/release/chairbook-server /app/chairbook-server
COPY --from=frontend-builder /build/frontend/dist /app/frontend/dist
COPY demo-seed/ /opt/chairbook/demo-seed/
COPY docker-entrypoint.sh /app/docker-entrypoint.sh

RUN chmod +x /app/docker-entrypoint.sh /app/chairbook-server \
  && mkdir -p /app/data/attachments /app/data/backups \
  && chown -R chairbook:chairbook /app /opt/chairbook

USER chairbook

ENV CHAIRBOOK_HOST=0.0.0.0
ENV CHAIRBOOK_PORT=8080
ENV CHAIRBOOK_MODE=demo
ENV CHAIRBOOK_DATA_DIR=/app/data

EXPOSE 8080

ENTRYPOINT ["/app/docker-entrypoint.sh"]
