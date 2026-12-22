# HANDOFF — kanbyte state snapshot + next-session TODO

**Recorded 2026-12-22 at session close.** Read this first in any future kanbyte
session. Everything below is committed + pushed; the dev board is in a fully
landed, deployed, verified state.

## Current state (all verified at close)

- **Head**: `e3d634a` (local = origin; the spec lane commits concurrently — ALWAYS
  `git fetch` + re-check head before committing/merging).
- **All 16 changes landed, every task box checked** (zero open tasks anywhere;
  `openspec/changes/archive/` intentionally EMPTY — the project uses ADDED-ONLY
  STACKING; base specs unpromoted; do NOT archive/promote without a deliberate
  owner decision).
- **Landed this arc**: align-agent-lifecycle (`d972747` — lifetime ticket agent,
  all-stage rosters, Done full closure) → add-session-naming (`544ae3f` — canonical
  `{ref} {ticket type} {session identifier}` format) → add-session-recovery
  (`51ee037` — reconnect/restart parity endpoints + launch menu + automatic-recovery
  tab parity) → add-e2e-flow-suite (`28796fc` + close-out `de20dd1` — the
  comprehensive three-leg e2e suite) → close-e2e-flow-divergences (`34f8dcf` —
  refusal-audit ×4 + roster-context spawn idempotency + swap archival; three
  divergences formally ACCEPTED, runbook §11 ALL RESOLVED).
- **Gates at close**: cargo 381/0 · validate 16/16 · Playwright 44/44 · fmt/clippy/
  types/check clean · two-run hermetic proof SUITE PASS (independently re-run) ·
  strays 0/0 · dev :8000 deployed on the current binary.
- **Dev server**: running the fixed binary; restart pattern (NEVER `pkill -f`):
  `pgrep -x kanbyte` → `kill <pid>` → `setsid nohup env SERVER_HOST=0.0.0.0 ./target/debug/kanbyte serve > /tmp/opencode/kanbyte-dev.log 2>&1 &`.
  The scheduler sweep is NOT running on dev — do NOT start it without owner
  approval (R7 stall-recovery could respawn agents).
- **Live-leg evidence ACCEPTED by the owner** (2026-12-22, recorded in
  `docs/E2E_FLOW_TEST_PLAN.md` §7): 8/9, the miss is the timebox artifact; D5
  contract verified 4/4 against real agents' output; no investigation.

## TODO — next kanbyte session (in priority order)

### 1. LIVE smoke, Scope A — THE standing TODO (owner-triggered)

The last unproven path combination: dev-server instance + the real OpenCode server
+ real herdr + the live-spawn gate ON. The runbook is ready:
**`docs/LIVE_SMOKE_RUNBOOK.md`**. WAIT for the owner's explicit "go" — it is
cost-bearing (~5–8 real LLM sessions, 10–20 min) and requires the owner present to
adjudicate (standing rule: owner-triggered + owner-present, never unsupervised).
Execution: baseline strays 0/0 → provision token (`tickets:write` + `settings:write`
+ `agents:write`) → `PUT /api/settings/live_spawn` true (db tier — no restart) →
walk A3–A7 (brief → lifetime agent `KB-<n> Brief KANBYTE` + BRIEF roster → green
light → create-spec → reconnect test → restart test) → cleanup A8 (soft-delete test
tickets, soft-archive EVERY created session, close herdr workspaces by label,
`DELETE /api/settings/live_spawn`, stray probe 0/0) → report per-step verdicts +
actual session cost. Runs are never hard-deleted (soft history). Abort criteria are
in the runbook. Scope B (full Brief→Done chain, ~20+ sessions) is a demo-day
exercise — only after Scope A passes and only with the owner.

### 2. Demo-prep (when the owner wants a demo)

- **Orphaned dev-board runs** (38 orphaned active runs / 28 tickets — the owner's
  call parked since before this arc): recommendation recorded + FOLLOWED = leave
  as-is (they're inert; sweep off; 0 alive sessions). If a clean board is needed
  for demo: write a one-shot ADDITIVE soft-stamp script (orphans → `Completed` +
  a note event, NO deletes) and run it with explicit owner sign-off.
- **Seed-script promotion**: `e2e/seed.mjs` works where needed; promote (runbook
  entry or a `laravel` command) only if repeatable dev-board seeding is wanted.
- Possibly the Scope B full-chain smoke as the demo centerpiece.

### 3. Milestone-time (only if/when the owner green-lights)

- **Spec promotion / archiving pass**: a deliberate decision — the added-only
  stacking convention is working; promotion would move base specs to
  `openspec/specs/` + archive changes. Never do it unprompted.
- **Ticket-content-edit follow-up** (add-agent-registry D4 pushback): spec as a
  small change only if the UX gap bites.

## Standing rules (binding — full history in the commit messages)

- **NO live agents as a side effect of testing.** Playwright always spawn-off
  (`KANBYTE_LIVE_SPAWN ??= 'false'` guard in playwright.config.ts); the full-flow
  suite's gate-on applies ONLY to its own isolated instance; herdr tests hermetic
  (shim/fakes/dead `HERDR_BIN`) — never touch the owner's real workspaces/tabs.
  Stray counts 0/0 before AND after every test run (herdr `KB-*` tabs + OpenCode
  `KB-*` alive sessions; password `~/.config/opencode/service.json`, basic auth
  `opencode:<pw>` vs `http://127.0.0.1:49374/api/session`, alive = no `time.archived`).
- **Coders don't commit to main** — the parent reviews, re-runs gates, commits +
  pushes. Additive commits only.
- **`openspec validate --all --strict` green** on any artifact change (currently
  16/16). GLOSSARY **ADD-ONLY** (supersession entries added; existing definitions
  untouched — one reported exception: the "Live spawn" precision fix, `34f8dcf`,
  kept per owner). Flow diagrams pinned/untouched.
- **Parity discipline**: no routes/scopes/events without a parity-matrix +
  AGENT_API + `parity_matrix_coverage.rs` update; kanbyte contains NO LLM logic
  (orchestration only); portability (env-driven, no new config keys); secrets
  env-only.
- **Escalation rule**: a test/build never patches the app under test — app gaps
  are STOP-and-report, they become separate changes.
- After ANY `src/` change lands: rebuild (`cargo build`) + redeploy dev :8000
  (restart pattern above) + verify endpoints 200. After any frontend change:
  `npm run build` before Playwright (e2e serves from `public/build`).

## Key documents

- `docs/E2E_FLOW_TEST_PLAN.md` — the e2e suite runbook (three legs, phase walk,
  §11 divergences ALL RESOLVED, §7 live-leg + owner acceptance).
- `docs/LIVE_SMOKE_RUNBOOK.md` — the owner-triggered smoke (TODO #1).
- `docs/AGENT_API.md` — the API surface + event vocabulary.
- `GLOSSARY.md` — terminology source of truth (add-only).
- `openspec/changes/<name>/` — every change's proposal/design/tasks/specs (all
  remain OPEN per stacking; `tasks.md` carries the reviewer notes).
- `openspec/diagrams/Flow.drawio` — the pinned flow (XML source of truth).
