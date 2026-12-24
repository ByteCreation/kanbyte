#!/usr/bin/env bash
# The full-flow E2E suite orchestrator (add-e2e-flow-suite; tasks 1–9; design
# D1–D10). Three legs + a gate phase + an optional live evidence leg, each with
# its own verdict; the suite exits 0 only when every GATING leg passes.
#
#   GATE   cargo test (no src/ regression — D8) + `openspec validate --all
#          --strict`. Skippable for dev iteration with E2E_FF_SKIP_GATE=1.
#   LEG A  the hermetic flow walk — the TWO-RUN PROOF (design D4/D6): the Leg A
#          walk runs TWICE back-to-back, each on a FRESH database + workspace,
#          both must PASS with strays 0/0 and the repo porcelain unchanged.
#   LEG B  the settings coverage (design D9) on its OWN fresh-DB boot: all 11
#          registry keys through the API door + the behavioral-effect probes,
#          each probe DELETE-restored before the next assertion.
#   LEG C  the existing Playwright suite + `cargo test --test
#          parity_matrix_coverage` + the contract pilots (Rust + Playwright) —
#          wired, NOT duplicated.
#   LIVE   (--live, design D7 — NON-GATING evidence): the supervisor walk once
#          against the REAL OpenCode + herdr. Adjudicated; never the gate.
#
# Usage: run.sh [--keep-evidence] [--live] [--repo <path>] [--legs a,b,c|all]
#
# Env knobs (all optional; defaults below):
#   E2E_FF_PORT (8890) / E2E_FF_SHIM_PORT (8891) — app + shim ports (clear of
#     the dev 8000, the container 8080, the Playwright shim 8897, the Playwright
#     app 8899, the real OpenCode 49374).
#   E2E_FF_WS_BASE (/tmp/opencode/kanbyte-e2e-ff) — workspace root; MUST be
#     disjoint from the repo (asserted below).
#   E2E_FF_SKIP_GATE (unset) — set to 1 to skip the cargo/openspec gate phase.
#   E2E_FF_LIVE_TIMEOUT (300) — seconds the live supervisor waits per poll leg.
set -euo pipefail

SUITE_DIR="$(cd "$(dirname "$0")" && pwd)"
APP_DIR="$(cd "$SUITE_DIR/../.." && pwd)"          # the kanbyte app dir (Cargo.toml)
# NOTE the subshell around the fallback: `a || b && c` parses as `(a || b) && c`,
# which would run BOTH git and pwd and put two lines in REPO (the git-clean
# backstop then compares empty-vs-empty — vacuous).
REPO="${E2E_FF_REPO:-$(git -C "$APP_DIR" rev-parse --show-toplevel 2>/dev/null || (cd "$APP_DIR/.." && pwd))}"

PORT="${E2E_FF_PORT:-8890}"
SHIM_PORT="${E2E_FF_SHIM_PORT:-8891}"
WS_BASE="${E2E_FF_WS_BASE:-/tmp/opencode/kanbyte-e2e-ff}"
SKIP_GATE="${E2E_FF_SKIP_GATE:-0}"
LIVE_TIMEOUT="${E2E_FF_LIVE_TIMEOUT:-300}"

KEEP_EVIDENCE=0
LIVE=0
LEGS="all"

while [ $# -gt 0 ]; do
    case "$1" in
        --keep-evidence) KEEP_EVIDENCE=1 ;;
        --live) LIVE=1 ;;
        --repo) REPO="$2"; shift ;;
        --legs) LEGS="$2"; shift ;;
        -h|--help)
            sed -n '2,30p' "$0"
            exit 0
            ;;
        *)
            echo "run.sh: unknown argument $1" >&2
            exit 1
            ;;
    esac
    shift
done

want_leg() {
    [ "$LEGS" = "all" ] && return 0
    echo ",$LEGS," | grep -q ",$1,"
}

# --- logging ------------------------------------------------------------------
RUN_LOG_DIR="$WS_BASE/_runs"
mkdir -p "$RUN_LOG_DIR"
RUN_ID="$(date -u +%Y%m%dT%H%M%SZ)-$$"
RUN_LOG="$RUN_LOG_DIR/$RUN_ID.log"
exec > >(tee -a "$RUN_LOG") 2>&1

say()  { printf '\n\033[1m== %s ==\033[0m\n' "$1"; }
ok()   { printf '  \033[32m✓\033[0m %s\n' "$1"; }
bad()  { printf '  \033[31m✗\033[0m %s\n' "$1"; }
note() { printf '    %s\n' "$1"; }

# Verdicts (gating legs default to FAIL until proven).
GATE_VERDICT="SKIP"
LEG_A_VERDICT="SKIP"
LEG_B_VERDICT="SKIP"
LEG_C_VERDICT="SKIP"
LIVE_VERDICT="SKIP"

# --- teardown -----------------------------------------------------------------
# The last boot's PIDs (so the trap can always clean up a half-finished run).
SERVER_PID=""
CURRENT_WS=""

teardown_boot() {
    # Kill the app + the shim, wait, and confirm the ports are free (stray 0/0).
    local ws="$1" server_pid="$2"
    local shim_pid=""
    [ -n "$server_pid" ] && kill "$server_pid" 2>/dev/null || true
    if [ -n "$ws" ] && [ -f "$ws/evidence/shim.pid" ]; then
        shim_pid="$(cat "$ws/evidence/shim.pid" 2>/dev/null || true)"
        [ -n "$shim_pid" ] && kill "$shim_pid" 2>/dev/null || true
    fi
    [ -n "$server_pid" ] && wait "$server_pid" 2>/dev/null || true
    # Give the ports a moment to release, then assert they are free.
    local i
    for i in $(seq 1 25); do
        if ! port_busy "$PORT" && ! port_busy "$SHIM_PORT"; then
            break
        fi
        sleep 0.2
    done
}

cleanup_all() {
    teardown_boot "$CURRENT_WS" "$SERVER_PID"
}
trap cleanup_all EXIT INT TERM

port_busy() {
    # A port is busy if something answers a TCP connect (bash /dev/tcp).
    (exec 3<>"/dev/tcp/127.0.0.1/$1") 2>/dev/null && { exec 3>&- 3<&-; return 0; } || return 1
}

wait_for_up() {
    local url="$1" timeout_s="${2:-40}" i
    for i in $(seq 1 "$timeout_s"); do
        if curl -sf -o /dev/null "$url" 2>/dev/null; then
            return 0
        fi
        sleep 1
    done
    return 1
}

# --- preconditions ------------------------------------------------------------
say "preconditions"
if [ ! -x "$APP_DIR/target/debug/kanbyte" ]; then
    bad "the app binary is missing — build it once: (cd $APP_DIR && cargo build)"
    exit 1
fi
ok "app binary present"
if [ ! -f "$APP_DIR/public/build/manifest.json" ]; then
    bad "frontend assets missing — build once: (cd $APP_DIR && npm run build)"
    exit 1
fi
ok "frontend manifest present"

# The workspace root MUST be disjoint from the repo (D1).
case "$WS_BASE" in
    "$REPO"/*)
        bad "the workspace base ($WS_BASE) is INSIDE the repo ($REPO) — D1 requires disjoint dirs"
        exit 1
        ;;
esac
mkdir -p "$WS_BASE"
ok "workspace base $WS_BASE is disjoint from the repo"

# The suite ports must be free (no dev server / leftover boot squatting them).
if port_busy "$PORT" || port_busy "$SHIM_PORT"; then
    bad "port $PORT or $SHIM_PORT is already busy — free them or set E2E_FF_PORT/E2E_FF_SHIM_PORT"
    exit 1
fi
ok "ports $PORT (app) + $SHIM_PORT (shim) are free"

# The repo baseline (porcelain) — the suite's own files are UNCOMMITTED, so the
# baseline is NON-EMPTY; every leg re-asserts the porcelain EQUALS it (D1).
REPO_BASELINE="$(git -C "$REPO" status --porcelain 2>/dev/null || true)"
note "repo baseline porcelain: $(printf '%s' "$REPO_BASELINE" | grep -c . || true) entries (suite files uncommitted by design)"
export KANBYTE_E2E_REPO_BASELINE="$REPO_BASELINE"

# The per-run random seed token (N2): env-only, never written to any file.
gen_token() { openssl rand -hex 24; }

repo_porcelain() { git -C "$REPO" status --porcelain 2>/dev/null || true; }

assert_repo_unchanged() {
    local now
    now="$(repo_porcelain)"
    if [ "$now" = "$REPO_BASELINE" ]; then
        ok "repo porcelain unchanged vs baseline"
        return 0
    fi
    bad "repo porcelain drifted from the baseline:"
    diff <(echo "$REPO_BASELINE") <(echo "$now") || true
    return 1
}

assert_no_strays() {
    # Hermetic stray-0/0: no orphan kanbyte/shim on the suite ports, and the
    # shim recording (if any) carries ONLY ses_ff_* session ids.
    local strays=0
    if port_busy "$PORT" || port_busy "$SHIM_PORT"; then
        bad "a suite port is still busy after teardown"
        strays=$((strays + 1))
    fi
    local ws="$1"
    if [ -n "$ws" ] && [ -f "$ws/evidence/opencode-recording.jsonl" ]; then
        # The SESSION ids only: every recorded event carries its session id right
        # after the event kind ({"event":"<kind>","id":"ses_ff_N",…}); a plain
        # "id":"…" grep would also catch the nested model object the shim records
        # from the create body ({"providerID":…,"id":"<model>"}) — Leg B's pin
        # probes set those, and they are NOT sessions.
        local foreign
        foreign="$(grep -oE '"event":"[a-z]+","id":"[^"]*"' "$ws/evidence/opencode-recording.jsonl" \
            | sed -E 's/.*"id":"([^"]*)".*/\1/' | grep -v '^ses_ff_' | grep -c . || true)"
        if [ "$foreign" != "0" ]; then
            bad "the shim recording carries $foreign non-ff session id(s)"
            strays=$((strays + 1))
        fi
    fi
    if [ "$strays" = "0" ]; then
        ok "strays 0/0 (ports free, recording ff-only)"
        return 0
    fi
    return 1
}

# --- boot / run helpers -------------------------------------------------------
boot_app() {
    # $1 = workspace dir, $2 = seed token, $3 = "1" for live mode (else hermetic).
    local ws="$1" token="$2" live="${3:-0}"
    rm -rf "$ws"
    mkdir -p "$ws/evidence"
    CURRENT_WS="$ws"
    E2E_FF_WORKSPACE="$ws" \
    E2E_FF_SEED_TOKEN="$token" \
    E2E_FF_PORT="$PORT" \
    E2E_FF_SHIM_PORT="$SHIM_PORT" \
    E2E_FF_LIVE="$live" \
        bash "$SUITE_DIR/webserver.sh" > "$ws/evidence/server.log" 2>&1 &
    SERVER_PID=$!
    if ! wait_for_up "http://127.0.0.1:$PORT/up" 40; then
        bad "the app never came up on :$PORT — server.log tail:"
        tail -20 "$ws/evidence/server.log" || true
        return 1
    fi
    ok "app up on :$PORT (ws=$ws)"
    return 0
}

run_harness() {
    # $1 = mode (a|b), $2 = ws, $3 = token, $4 = extra args ("--live" or "").
    local mode="$1" ws="$2" token="$3" extra="${4:-}"
    KANBYTE_E2E_SEED_TOKEN="$token" \
        node "$SUITE_DIR/harness.mjs" \
        --mode "$mode" --ws "$ws" --base-url "http://127.0.0.1:$PORT" \
        --shim-port "$SHIM_PORT" --repo "$REPO" $extra
}

preserve_or_clean() {
    # $1 = ws. With --keep-evidence the bundle stays; else it is removed.
    local ws="$1"
    if [ "$KEEP_EVIDENCE" = "1" ]; then
        ok "evidence preserved at $ws/evidence"
    else
        rm -rf "$ws"
    fi
}

# ===========================================================================
say "suite $RUN_ID  (legs=$LEGS live=$LIVE keep-evidence=$KEEP_EVIDENCE)"
note "repo=$REPO  app=$APP_DIR  ports=$PORT/$SHIM_PORT"

# --- GATE ---------------------------------------------------------------------
if [ "$SKIP_GATE" = "1" ]; then
    say "GATE — skipped (E2E_FF_SKIP_GATE=1)"
    GATE_VERDICT="SKIP"
else
    say "GATE — cargo test + openspec validate"
    gate_ok=1

    # cargo test: the no-src-regression gate (D8). Exit 0 == 0 failures.
    note "running cargo test (this compiles + runs the full suite)…"
    if (cd "$APP_DIR" && cargo test) > "$RUN_LOG_DIR/$RUN_ID-cargo-test.log" 2>&1; then
        passed="$(grep -oE '[0-9]+ passed' "$RUN_LOG_DIR/$RUN_ID-cargo-test.log" | awk '{s+=$1} END {print s}')"
        ok "cargo test green (${passed:-?} passed, 0 failed)"
    else
        bad "cargo test FAILED — see $RUN_LOG_DIR/$RUN_ID-cargo-test.log"
        tail -30 "$RUN_LOG_DIR/$RUN_ID-cargo-test.log" || true
        gate_ok=0
    fi

    # openspec validate --all --strict.
    if (cd "$REPO" && openspec validate --all --strict) > "$RUN_LOG_DIR/$RUN_ID-openspec.log" 2>&1; then
        totals="$(grep -oE 'Totals: [0-9]+ passed, [0-9]+ failed' "$RUN_LOG_DIR/$RUN_ID-openspec.log" | tail -1)"
        ok "openspec validate --strict green (${totals:-all passed})"
    else
        bad "openspec validate FAILED — see $RUN_LOG_DIR/$RUN_ID-openspec.log"
        tail -20 "$RUN_LOG_DIR/$RUN_ID-openspec.log" || true
        gate_ok=0
    fi

    if [ "$gate_ok" = "1" ]; then
        GATE_VERDICT="PASS"
    else
        GATE_VERDICT="FAIL"
    fi
fi

# --- LEG A: the two-run proof -------------------------------------------------
if want_leg a; then
    say "LEG A — the hermetic flow walk (two-run proof)"
    leg_a_ok=1
    for run in 1 2; do
        note "run $run/2 — fresh DB + workspace"
        ws="$WS_BASE/leg-a-run$run-$RUN_ID"
        token="$(gen_token)"
        if ! boot_app "$ws" "$token" 0; then
            leg_a_ok=0
            teardown_boot "$ws" "$SERVER_PID"
            SERVER_PID=""
            continue
        fi
        if run_harness a "$ws" "$token" ""; then
            ok "run $run: Leg A walk PASS"
        else
            bad "run $run: Leg A walk FAIL — see $ws/evidence/plan.log"
            leg_a_ok=0
        fi
        teardown_boot "$ws" "$SERVER_PID"
        SERVER_PID=""
        if ! assert_no_strays "$ws"; then
            leg_a_ok=0
        fi
        if ! assert_repo_unchanged; then
            leg_a_ok=0
        fi
        preserve_or_clean "$ws"
    done
    if [ "$leg_a_ok" = "1" ]; then
        LEG_A_VERDICT="PASS"
        ok "LEG A verdict: PASS (two-run proof — both runs green, strays 0/0)"
    else
        LEG_A_VERDICT="FAIL"
        bad "LEG A verdict: FAIL"
    fi
fi

# --- LEG B: settings coverage (dedicated fresh-DB boot) -----------------------
if want_leg b; then
    say "LEG B — the settings coverage (dedicated fresh-DB boot)"
    ws="$WS_BASE/leg-b-$RUN_ID"
    token="$(gen_token)"
    if boot_app "$ws" "$token" 0 && run_harness b "$ws" "$token" ""; then
        LEG_B_VERDICT="PASS"
        ok "LEG B verdict: PASS"
    else
        LEG_B_VERDICT="FAIL"
        bad "LEG B verdict: FAIL — see $ws/evidence/plan.log"
    fi
    teardown_boot "$ws" "$SERVER_PID"
    SERVER_PID=""
    assert_no_strays "$ws" || LEG_B_VERDICT="FAIL"
    assert_repo_unchanged || LEG_B_VERDICT="FAIL"
    preserve_or_clean "$ws"
fi

# --- LEG C: wire the existing suites (no duplication) -------------------------
if want_leg c; then
    say "LEG C — parity + contract + Playwright (wired, not duplicated)"
    leg_c_ok=1

    note "cargo test --test parity_matrix_coverage…"
    if (cd "$APP_DIR" && cargo test --test parity_matrix_coverage) > "$RUN_LOG_DIR/$RUN_ID-parity.log" 2>&1; then
        ok "parity_matrix_coverage green"
    else
        bad "parity_matrix_coverage FAILED — see $RUN_LOG_DIR/$RUN_ID-parity.log"
        tail -20 "$RUN_LOG_DIR/$RUN_ID-parity.log" || true
        leg_c_ok=0
    fi

    note "cargo test --test contract (the dual-path contract pilots)…"
    if (cd "$APP_DIR" && cargo test --test contract) > "$RUN_LOG_DIR/$RUN_ID-contract.log" 2>&1; then
        ok "contract pilots (Rust) green"
    else
        bad "contract pilots (Rust) FAILED — see $RUN_LOG_DIR/$RUN_ID-contract.log"
        tail -20 "$RUN_LOG_DIR/$RUN_ID-contract.log" || true
        leg_c_ok=0
    fi

    note "npx playwright test (the full Playwright suite, incl. settings.spec.ts)…"
    if (cd "$APP_DIR" && npx playwright test) > "$RUN_LOG_DIR/$RUN_ID-playwright.log" 2>&1; then
        summary="$(grep -oE '[0-9]+ passed' "$RUN_LOG_DIR/$RUN_ID-playwright.log" | tail -1)"
        ok "Playwright green (${summary:-all passed})"
    else
        bad "Playwright FAILED — see $RUN_LOG_DIR/$RUN_ID-playwright.log"
        tail -30 "$RUN_LOG_DIR/$RUN_ID-playwright.log" || true
        leg_c_ok=0
    fi

    if [ "$leg_c_ok" = "1" ]; then
        LEG_C_VERDICT="PASS"
    else
        LEG_C_VERDICT="FAIL"
    fi
fi

# --- LIVE (non-gating evidence) ------------------------------------------------
if [ "$LIVE" = "1" ]; then
    say "LIVE — the supervisor walk (NON-GATING evidence, design D7)"
    ws="$WS_BASE/leg-live-$RUN_ID"
    token="$(gen_token)"
    live_ok=1
    if E2E_FF_LIVE_TIMEOUT="$LIVE_TIMEOUT" boot_app "$ws" "$token" 1; then
        # The harness reads E2E_FF_LIVE_TIMEOUT in MILLISECONDS (the runbook
        # knob is seconds — convert here; the name must match the harness).
        if E2E_FF_LIVE_TIMEOUT="$((LIVE_TIMEOUT * 1000))" run_harness a "$ws" "$token" "--live"; then
            ok "live supervisor walk completed (adjudicate the evidence at $ws/evidence)"
        else
            bad "live supervisor walk reported failures (adjudication — non-gating)"
            live_ok=0
        fi
        # Live stray check: the real OpenCode sessions + herdr tabs the walk
        # created are archived at the Done close; report what is left (adjudicated).
        note "live leg touched the REAL environment — review $ws/evidence for adjudication"
    else
        bad "live boot failed — see $ws/evidence/server.log"
        live_ok=0
    fi
    teardown_boot "$ws" "$SERVER_PID"
    SERVER_PID=""
    if [ "$live_ok" = "1" ]; then
        LIVE_VERDICT="PASS"
    else
        LIVE_VERDICT="FAIL"
    fi
    preserve_or_clean "$ws"
fi

# --- unified verdict ------------------------------------------------------------
say "UNIFIED VERDICT"
printf '  GATE   %s\n' "$GATE_VERDICT"
printf '  LEG A  %s (two-run proof)\n' "$LEG_A_VERDICT"
printf '  LEG B  %s (settings coverage)\n' "$LEG_B_VERDICT"
printf '  LEG C  %s (parity + contract + Playwright)\n' "$LEG_C_VERDICT"
printf '  LIVE   %s (non-gating)\n' "$LIVE_VERDICT"
note "run log: $RUN_LOG"

# Exit 0 only when every GATING leg that ran is PASS (live is advisory).
exit_code=0
for v in "$GATE_VERDICT" "$LEG_A_VERDICT" "$LEG_B_VERDICT" "$LEG_C_VERDICT"; do
    [ "$v" = "PASS" ] || exit_code=1
done
# A skipped gate is allowed (dev iteration), but a skipped leg that was
# requested is not — want_leg gates which legs run; SKIP only arises from the
# explicit E2E_FF_SKIP_GATE, which is intentional.

if [ "$exit_code" = "0" ]; then
    say "SUITE PASS"
else
    say "SUITE FAIL"
fi
exit "$exit_code"