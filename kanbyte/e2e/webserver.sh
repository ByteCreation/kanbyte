#!/usr/bin/env bash
# Boots the KanByte app for the Playwright suite (Phase G4; build plan 7.4).
#
# Design (documented in docs/click-through-checklist.md, G4 section):
#
# - PREFER the pre-built ./target/debug/kanbyte binary over `cargo run`: a
#   parallel build may hold the cargo target lock, and the suite must never
#   block on it. One-time build step when the binary is missing: `cargo build`.
#   (The frontend assets are built separately — `npm run build` — and the app
#   serves them from public/build; a missing manifest fails fast below.)
# - THROWAWAY database: a fresh DATABASE_URL (E2E_DATABASE_URL / derived from
#   E2E_DB_FILE, default storage/app/e2e.sqlite) is deleted on every boot, then
#   migrated. `serve` does NOT auto-migrate, so `migrate --force` runs first
#   (idempotent; --force skips the production confirmation prompt in CI).
# - NO mocked backend (platform-and-testing R4): the real binary, real SQLite,
#   real services, real endpoints. The nginx-front leg is DEFERRED to H1
#   (docker is down on this host — adjudicated G4 scope note); the suite runs
#   against the app AS SERVED BY THE BINARY.
set -euo pipefail
cd "$(dirname "$0")/.."

BIN="${E2E_BIN:-./target/debug/kanbyte}"
PORT="${E2E_PORT:-8899}"
DB_FILE="${E2E_DB_FILE:-storage/app/e2e.sqlite}"

if [ ! -x "$BIN" ]; then
    echo "e2e: $BIN not found — build the app binary once with: cargo build" >&2
    exit 1
fi
if [ ! -f public/build/manifest.json ]; then
    echo "e2e: frontend assets missing — build them once with: npm run build" >&2
    exit 1
fi

# Fresh throwaway database on every boot (WAL sidecars included).
rm -f "$DB_FILE" "$DB_FILE-wal" "$DB_FILE-shm"

# Migrate before serving (serve does not auto-migrate).
"$BIN" migrate --force

exec "$BIN" serve --port "$PORT"