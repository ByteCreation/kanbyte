#!/usr/bin/env bash
# Boots the Kanbyte app for the Playwright suite (Phase G4; build plan 7.4).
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
# - HERMETIC EXTERNAL DEPENDENCY (add-session-recovery): the recovery legs
#   (reconnect/restart) drive the OpenCode adapter + the herdr port. The
#   developer's `.env` points OPENCODE_API_URL at the REAL local server and
#   the herdr bin default is the REAL herdr — the suite must never touch
#   either (isolation: no real sessions, no real workspaces/tabs, strays 0/0).
#   So this boot:
#     - starts a STATELESS rule-based OpenCode shim (e2e/opencode-shim.mjs)
#       on E2E_SHIM_PORT (default 8897 — clear of dev 8000, container 8080,
#       the app 8899, the real server 49374) and points OPENCODE_API_URL at
#       it; a shim already listening is REUSED (the rules are stateless);
#     - blanks OPENCODE_MODEL (the pin chain falls through to the server
#       default) and sets a DUMMY OPENCODE_PASSWORD (the adapter fails closed
#       without one; the shim ignores auth — the real secret stays out of the
#       test process);
#     - points HERDR_BIN at a DEAD path (the adapter degrades to synthetic
#       tab handles, warned — the DB tab records still attach; no real herdr
#       call, no real workspace/tab).
#   R4 is preserved: the app under test is still the real binary with real
#   services — the shim stands in for the EXTERNAL OpenCode server the suite
#   never drove before (no existing spec reaches it; live spawn is off),
#   exactly like the Rust suite's shim (tests/session_recovery/support.rs).
# - SETTINGS FILE TIER (add-file-driven-config D2/D4): KANBYTE_ENV points at
#   a scratch kanbyte.env (storage/app/e2e-kanbyte.env by default — gitignored,
#   deleted on every boot). MISSING at boot = first start; the first request's
#   ensure_first_start seeds it from the process-env settings keys below (the
#   hermetic overrides ride the migration; KANBYTE_LIVE_SPAWN comes from
#   playwright.config.ts — the spawn guard). THE ESSENTIAL CONFIG RIDES THE
#   SAME PATH (enforce-config-dependencies): KANBYTE_PROJECT_DIR seeds
#   project_dir, so the suite's fixtures create tickets (the creation gate
#   passes) and the board's guidance dialog + amber indicator stay quiet on a
#   working instance — the config-dependencies spec (e2e/config-dependencies
#   .spec.ts) clears + restores it to exercise the incomplete state. The
#   file's presence IS the first-start claim, consumed by the migration at the
#   first request — the wizard spec (e2e/setup.spec.ts) deletes the file
#   mid-suite (the claim is spent; no re-seed) and restores the baseline.
#   OPENCODE_PASSWORD stays ENV-ONLY (secrets never ride the file — D5).
set -euo pipefail
cd "$(dirname "$0")/.."

BIN="${E2E_BIN:-./target/debug/kanbyte}"
PORT="${E2E_PORT:-8899}"
DB_FILE="${E2E_DB_FILE:-storage/app/e2e.sqlite}"
SHIM_PORT="${E2E_SHIM_PORT:-8897}"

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

# The settings file tier (add-file-driven-config D2/D4): a scratch kanbyte.env
# — MISSING at boot = first start; the FIRST request's ensure_first_start seeds
# it from the process-env settings keys exported below (the hermetic overrides
# ride the migration — the settings env tier itself retired). The wizard spec
# (e2e/setup.spec.ts) deletes + rebuilds it mid-suite and restores the
# baseline; CI always starts fresh.
KANBYTE_ENV="${E2E_KANBYTE_ENV:-storage/app/e2e-kanbyte.env}"
rm -f "$KANBYTE_ENV"
export KANBYTE_ENV

# Migrate before serving (serve does not auto-migrate).
"$BIN" migrate --force

# The hermetic OpenCode shim (header comment): reuse a shim already listening
# (a previous run's orphan — the rules are stateless), else boot one and wait
# for it to listen (the shim self-exits when the app dies — see its header).
if ! curl -sf -o /dev/null "http://127.0.0.1:${SHIM_PORT}/api/session/probe"; then
    node e2e/opencode-shim.mjs "$SHIM_PORT" "$PORT" &
    for _ in $(seq 1 50); do
        if curl -sf -o /dev/null "http://127.0.0.1:${SHIM_PORT}/api/session/probe"; then
            break
        fi
        sleep 0.2
    done
fi

# The process environment WINS over `.env` (the DATABASE_URL pattern above):
# the app's OpenCode endpoint + herdr bin resolve hermetic for the whole
# suite (no existing spec drives either — the override is additive to them).
export OPENCODE_API_URL="http://127.0.0.1:${SHIM_PORT}"
export OPENCODE_PASSWORD="e2e-shim-password"
export OPENCODE_MODEL=""
export HERDR_BIN="/nonexistent/herdr-kanbyte-e2e"

# The essential config (enforce-config-dependencies): the first request's
# first-start migration seeds project_dir from this key (the same path the
# hermetic overrides ride) — the e2e instance becomes a WORKING instance: the
# ticket fixtures pass the creation gate and the guidance dialog / amber
# indicator stay quiet (e2e/config-dependencies.spec.ts clears + restores it
# for the incomplete-config legs). The scratch project dir lives under
# gitignored storage/app/ (D1 isolation — disjoint from the repo's code).
export KANBYTE_PROJECT_DIR="${E2E_PROJECT_DIR:-$(pwd)/storage/app/e2e-project}"
mkdir -p "$KANBYTE_PROJECT_DIR"

# The directory picker (enforce-config-dependencies Batch F — the reviewer's
# NOTE 2, test hygiene): the picker endpoint spawns the platform's NATIVE OS
# dialog — on a dev host WITH a display, a suite click would pop a REAL dialog
# on the owner's screen and block until the server-side bound. The serve
# process runs with a SANITIZED PATH: every ladder rung (zenity/kdialog/yad)
# is missing → the graceful degradation (the suite's picker legs assert the
# graceful outcome + the unchanged input, never drive a real dialog). The
# mechanism itself is pinned hermetically (the cargo fake-binary unit tests —
# src/infra/picker.rs). Nothing else in the suite needs the server's PATH
# (herdr is dead-pathed above, OpenCode rides the shim URL, live spawn is
# off — the spawn guard in playwright.config.ts).
exec env PATH=/nonexistent "$BIN" serve --port "$PORT"