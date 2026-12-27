# syntax=docker/dockerfile:1
#
# KanByte container skeleton (build plan A3 / design decisions 10 + 12).
#
# Arch-agnostic: every base image is multi-arch and no stage pins a platform
# or runs an arch-specific step, so `docker buildx build --platform linux/arm64`
# (A6's gate) builds this as-is under QEMU. All host-specific values come from
# environment variables at runtime — nothing workstation-specific is baked in.

# ---------- node-builder: Inertia React production assets ----------
FROM node:22-bookworm-slim AS node-builder

WORKDIR /app

# The scaffold's .npmrc carries `ignore-scripts=true` (laravel-rust 0.4.0
# security default: dependency install scripts never run during install).
# Verified: `npm ci` + `npm run build` complete under that restriction on
# Linux — the only lockfile entry with an install script is `fsevents`, which
# is macOS-only and optional, and `ignore-scripts` does not block the
# project's own scripts. No allowance needed.
COPY package.json package-lock.json .npmrc ./
RUN --mount=type=cache,target=/root/.npm npm ci

COPY vite.config.ts tsconfig.json ./
COPY resources/ resources/
COPY public/ public/
RUN npm run build

# ---------- rust-builder: release binary ----------
# `rust:1` tracks current stable (>= MSRV 1.99 required by Cargo.toml).
FROM rust:1-bookworm AS rust-builder

WORKDIR /app

COPY Cargo.toml Cargo.lock build.rs ./
COPY src/ src/
COPY database/ database/
COPY prompts/ prompts/

# Cache the crate registry and target dir; copy the binary out of the target
# cache mount into the image so the runtime stage can COPY --from it.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    cargo build --release \
    && cp /app/target/release/kanbyte /kanbyte

# ---------- runtime: nginx + app binary under supervisord ----------
# One container per project (decision 10): nginx is the front listener, the
# Laravel Rust binary listens on localhost inside the same container.
FROM debian:bookworm-slim AS runtime

# ca-certificates: the app uses rustls-native-certs for outbound TLS
# (OpenCode API etc.) and needs a CA bundle in the runtime image.
RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        ca-certificates \
        gettext-base \
        nginx \
        supervisor \
    && rm -rf /var/lib/apt/lists/*

RUN useradd --system --create-home --shell /usr/sbin/nologin kanbyte

WORKDIR /app

COPY --from=rust-builder --chown=kanbyte:kanbyte /kanbyte ./kanbyte
COPY --from=node-builder --chown=kanbyte:kanbyte /app/public ./public
COPY --chown=kanbyte:kanbyte resources/views/ resources/views/
COPY --chown=kanbyte:kanbyte prompts/ prompts/
COPY --chown=kanbyte:kanbyte docker/supervisord.conf /etc/supervisord.conf
COPY --chown=kanbyte:kanbyte docker/nginx.conf.template /app/docker/nginx.conf.template
COPY --chown=kanbyte:kanbyte docker/entrypoint.sh /usr/local/bin/entrypoint

# Writable app state (SQLite WAL database, sessions, logs). The compose file
# mounts a portable named volume here. This RUN executes before `USER
# kanbyte`, so storage must be chowned explicitly.
RUN mkdir -p storage/app storage/framework/sessions storage/framework/cache/data storage/logs \
    /tmp/nginx \
    && chmod +x /usr/local/bin/entrypoint \
    && chown -R kanbyte:kanbyte storage /etc/nginx /var/log/nginx /tmp/nginx

# Env-driven config (decision 12). APP_URL must match the Host header the
# app receives: the framework's TrustHosts middleware rejects mismatched
# hosts with a 400 in production (the port is ignored). The default matches
# the loopback-published address; set APP_URL for other hostnames/IPs.
# SQLite defaults: relative path resolved against APP_BASE_PATH, so the
# database lives on the mounted /app/storage volume (portable, decision 12).
ENV APP_ENV=production \
    APP_DEBUG=false \
    APP_URL=http://127.0.0.1:8080 \
    APP_BASE_PATH=/app \
    DB_CONNECTION=sqlite \
    DATABASE_URL=sqlite://storage/app/database.sqlite?mode=rwc&journal_mode=wal&synchronous=normal \
    SERVER_HOST=0.0.0.0 \
    SERVER_PORT=8000 \
    NGINX_PORT=8080 \
    LOG_CHANNEL=stderr

USER kanbyte

EXPOSE 8080

ENTRYPOINT ["/usr/local/bin/entrypoint"]