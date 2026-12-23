#!/usr/bin/env bash
# Boots the KanByte app for the full-flow suite (add-e2e-flow-suite; task 1.2;
# design D1/D2 — the `e2e/webserver.sh` pattern, extended for the full-flow run).
#
# The isolation contract (D1 — project directory management): the PROJECT
# directory (the kanbyte repo) and the OUTPUT directory (<WS>) are always
# disjoint; the throwaway database lives at <WS>/db.sqlite (DATABASE_URL —
# the established pattern), so no database file ever touches the repo and the
# trap teardown removes it with everything else. The git-clean assertion is
# the enforcement backstop (run.sh records the baseline + re-asserts).
#
# - PREFER the pre-built ./target/debug/kanbyte binary over `cargo run` (the
#   suite must never block on a parallel build's cargo lock); a missing binary
#   or frontend manifest fails fast below.
# - FRESH throwaway database on every boot: <WS>/db.sqlite deleted (WAL sidecars
#   included), then `migrate --force` (serve does NOT auto-migrate).
# - HERMETIC EXTERNAL DEPENDENCIES (isolation: no real sessions, no real
#   workspaces/tabs, strays 0/0 — the developer's `.env` must never win):
#     - OPENCODE_API_URL → the RECORDING full-flow shim (e2e/full-flow/
#       opencode-shim.mjs) on E2E_FF_SHIM_PORT (default 8891 — clear of the dev
#       8000, the container 8080, the Playwright shim 8897, the Playwright app
#       8899, the real OpenCode 49374); OPENCODE_MODEL blanked (the pin chain
#       falls through to the server default); a DUMMY OPENCODE_PASSWORD (the
#       adapter fails closed without one; the shim ignores auth — the real
#       secret stays out of the test process);
#     - HERDR_BIN → a DEAD path (the adapter degrades to synthetic tab handles,
#       warned — the DB tab records still attach; no real herdr call);
#     - the process environment WINS over `.env` (the DATABASE_URL pattern):
#       every override below is exported here, so the suite never reads the
#       developer's real OpenCode endpoint, password, or seed token.
# - LIVE SPAWN ON (task 1.1): KANBYTE_LIVE_SPAWN=on — the first-load migration
#   (add-file-driven-config D4) seeds kanbyte.env from the process-env settings
#   keys at the first web request, normalizing "on" → true; the walk asserts
#   the full roster lifecycle. KANBYTE_HIGH_THINKING=false is seeded too, so
#   the Leg B high-thinking probe has a distinguishable baseline (file false →
#   probe true → restored file false). The env exports below are the
#   migration's SEED SOURCE (the settings env tier itself retired).
# - SEED TOKEN (N2): E2E_FF_SEED_TOKEN — a per-run RANDOM value, env-only,
#   never committed, never written to any file; run.sh generates it and passes
#   it to the app (KANBYTE_SEED_TOKEN) and the harness (its env) only.
set -euo pipefail
cd "$(dirname "$0")/../.."

BIN="${E2E_BIN:-./target/debug/kanbyte}"
PORT="${E2E_FF_PORT:-8890}"
SHIM_PORT="${E2E_FF_SHIM_PORT:-8891}"
WS="${E2E_FF_WORKSPACE:?E2E_FF_WORKSPACE is required — the per-run workspace root (outside the repo)}"
SEED_TOKEN="${E2E_FF_SEED_TOKEN:?E2E_FF_SEED_TOKEN is required — a per-run random value, env-only}"

if [ ! -x "$BIN" ]; then
    echo "full-flow: $BIN not found — build the app binary once with: cargo build" >&2
    exit 1
fi
if [ ! -f public/build/manifest.json ]; then
    echo "full-flow: frontend assets missing — build them once with: npm run build" >&2
    exit 1
fi

# The workspace layout (D1): work/ (the agents' world — every generated file),
# evidence/ (the recording, the plan log, the snapshot), db.sqlite (this boot).
mkdir -p "$WS/work" "$WS/evidence"

# Fresh throwaway database on every boot (WAL sidecars included).
rm -f "$WS/db.sqlite" "$WS/db.sqlite-wal" "$WS/db.sqlite-shm"
export DATABASE_URL="sqlite://${WS}/db.sqlite?mode=rwc&journal_mode=wal&synchronous=normal"

# The settings file tier (add-file-driven-config D2/D4): a per-run scratch
# kanbyte.env — MISSING at boot = first start; the FIRST web request's
# ensure_first_start migrates it from the process-env settings keys exported
# below (the env exports KEEP WORKING via that seeding — the boot's hermetic
# overrides + the live-spawn opt-in ride the migration, never a tier).
rm -f "$WS/kanbyte.env"
export KANBYTE_CONF="$WS/kanbyte.env"

# Migrate before serving (serve does not auto-migrate; --force skips the
# production confirmation prompt).
"$BIN" migrate --force

# The external-dependency tier. TWO modes (the single boot path — run.sh owns
# which):
#   HERMETIC (default, E2E_FF_LIVE unset): the RECORDING shim stands in for the
#     external OpenCode server; a DEAD herdr bin degrades to synthetic tab
#     handles. Nothing real is touched (strays 0/0 by construction).
#   LIVE (E2E_FF_LIVE=1, design D7 — NON-GATING evidence only): the REAL
#     OpenCode server (OPENCODE_API_URL + the password from the local
#     service.json) and the REAL herdr bin — the suite DOES touch the real
#     environment here (real KB-* sessions/tabs), which is why live is opt-in,
#     adjudicated, and never the hermetic gate.
LIVE="${E2E_FF_LIVE:-0}"

# Fail fast if either port is occupied. The full-flow shim is STATEFUL + a
# recorder — silently reusing a stale one (a previous boot's orphan still
# holding the port) would corrupt the recording (wrong log path, stale session
# state), so this boot refuses to start on a busy port instead of reusing it.
# (run.sh also asserts both ports free in its preconditions + between boots.)
port_in_use() { (exec 3<>"/dev/tcp/127.0.0.1/$1") 2>/dev/null && { exec 3>&- 3<&-; return 0; } || return 1; }
if port_in_use "$PORT"; then
    echo "full-flow: app port ${PORT} is already busy — free it or set E2E_FF_PORT" >&2
    exit 1
fi
if [ "$LIVE" != "1" ] && port_in_use "$SHIM_PORT"; then
    echo "full-flow: shim port ${SHIM_PORT} is already busy (a stale shim?) — free it or set E2E_FF_SHIM_PORT" >&2
    exit 1
fi

if [ "$LIVE" = "1" ]; then
    SERVICE_JSON="${E2E_FF_SERVICE_JSON:-$HOME/.config/opencode/service.json}"
    if [ ! -f "$SERVICE_JSON" ]; then
        echo "full-flow: live mode needs the OpenCode service.json at $SERVICE_JSON" >&2
        exit 1
    fi
    REAL_PASSWORD="$(python3 -c "import json,sys; print(json.load(open(sys.argv[1]))['password'])" "$SERVICE_JSON")"
    export OPENCODE_API_URL="${E2E_FF_OPENCODE_URL:-http://127.0.0.1:49374}"
    export OPENCODE_PASSWORD="$REAL_PASSWORD"
    export HERDR_BIN="${E2E_FF_HERDR_BIN:-herdr}"
    # No shim in live mode — the real server is the OpenCode endpoint.
    echo "full-flow: LIVE mode — real OpenCode at ${OPENCODE_API_URL}, real herdr (${HERDR_BIN})"
else
    # The recording shim (header comment): boot one, record its PID (run.sh
    # kills it explicitly at teardown — stray-0/0 hygiene — beyond the shim's
    # self-exit), and wait for it to listen (fail fast if it never does).
    export E2E_SHIM_LOG="${WS}/evidence/opencode-recording.jsonl"
    node e2e/full-flow/opencode-shim.mjs "$SHIM_PORT" "$PORT" &
    SHIM_PID=$!
    echo "$SHIM_PID" > "$WS/evidence/shim.pid"
    SHIM_UP=0
    for _ in $(seq 1 50); do
        if curl -sf -o /dev/null "http://127.0.0.1:${SHIM_PORT}/healthz"; then
            SHIM_UP=1
            break
        fi
        sleep 0.2
    done
    if [ "$SHIM_UP" != "1" ]; then
        echo "full-flow: the recording shim never came up on port ${SHIM_PORT}" >&2
        kill "$SHIM_PID" 2>/dev/null || true
        exit 1
    fi

    # The hermetic overrides (process env WINS over `.env` — the header comment).
    export OPENCODE_API_URL="http://127.0.0.1:${SHIM_PORT}"
    export OPENCODE_PASSWORD="e2e-ff-shim-password"
    export OPENCODE_MODEL=""
    export HERDR_BIN="/nonexistent/herdr-kanbyte-e2e-ff"
fi

# The shared overrides (both modes): live spawn ON, high thinking pinned false
# (the first-load migration seeds both into kanbyte.env — Leg B's file-tier
# probes have a distinguishable baseline), the API base + seed token + app URL
# the connection header and auth need.
export KANBYTE_LIVE_SPAWN="on"
export KANBYTE_HIGH_THINKING="false"
export KANBYTE_API_BASE="http://127.0.0.1:${PORT}/api"
export KANBYTE_SEED_TOKEN="$SEED_TOKEN"
export APP_URL="http://127.0.0.1:${PORT}"

exec "$BIN" serve --port "$PORT"