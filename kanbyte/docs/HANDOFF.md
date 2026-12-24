# HANDOFF — kanbyte state snapshot + next-session TODO

**Recorded 2026-12-24 at session close.** Read this first in any future kanbyte
session. Everything below is committed + pushed; the dev board is in a fully
landed, deployed, verified state.

## Current state (all verified at close)

- **Head**: `d11d89e` (local = origin; the spec lane commits concurrently — ALWAYS
  `git fetch` + re-check head before committing/merging). This HANDOFF refresh
  follows as the next docs commit (the `6f2c5ad` pattern: the snapshot records the
  code head, not its own commit).
- **All 21 changes landed, every task box checked** (zero open tasks anywhere;
  `openspec/changes/archive/` intentionally EMPTY — the project uses ADDED-ONLY
  STACKING; base specs unpromoted; do NOT archive/promote without a deliberate
  owner decision).
- **Landed since the 2026-12-22 close** (`e3d634a` → `d11d89e`): the settings-UX
  arc (add-developer-section-deep-links `bd0e14a` + restructure-settings-rows
  `55417dd` + add-settings-header-controls `04d1baa` + owner-directed no-delta
  fixes `eb5b7b6`/`bc123a1`) → **add-in-project-mode** (`cd062be` — the
  `.kanbyte/` vendored deployment, two-mode support) → **add-file-driven-config**
  (`d15332a` — kanbyte.env file-tier settings as the single source of truth; the
  db-override layer + settings env tier RETIRED; first-start wizard + one-shot
  migration; OpenCode model discovery; `project_dir`) → owner-directed
  **KANBYTE_ENV rename** (`869fd2c` — `KANBYTE_CONF` → `KANBYTE_ENV`, clean break,
  no compat alias) → **docs alignment** (`d11d89e` — DEPLOYMENT container section
  to file-tier semantics, `.env.example` settings keys annotated as first-start
  seed sources, the `KANBYTE_ENV` compose passthrough + the volume-persistence
  answer).
- **File-tier landscape**: settings live in `kanbyte.env` (flat `key = value`;
  CWD-relative discovery — `kanbyte/kanbyte.env` active-dev, `.kanbyte/kanbyte.env`
  in-project); the `KANBYTE_ENV` env var overrides the path (test infra +
  containers; renamed from `KANBYTE_CONF` per the owner, 2026-12-24 — clean break);
  secrets (`OPENCODE_PASSWORD`, `KANBYTE_SEED_TOKEN`) stay env-only, never served,
  never seeded. The one-shot first-load migration seeds the file from db overrides
  (db wins) + the process-env settings keys (empties skipped, booleans normalized)
  — **the dev instance seeded 2026-12-24: `theme = dark` (db) + the dev env trio
  (`opencode_api_url`, `opencode_model`, `live_spawn = true`), 4 keys, no secrets,
  no wizard redirect**. The deferred spawn-time workspace-injection TODO is
  RESOLVED by `project_dir` (the production docroot rides the connection header;
  D1 test-output isolation unchanged — `E2E_FF_WS_BASE`/workspaces stand).
- **Gates at close**: cargo 415/0 · validate 21/21 · Playwright 52/52 ·
  fmt/clippy/types/check/build clean · strays 0/0 — and the OpenCode baseline is
  NOW truly clean: the 92 historical `KB-*` sessions (Dec-22 live-leg era,
  `/home/adam` project) were bulk SOFT-ARCHIVED with owner sign-off (2026-12-24;
  PATCH `archived:true`, never hard-delete) — future stray probes should read 0,
  not 92.
- **Dev server**: redeployed 2026-12-24 09:38 onto the file-tier + rename binary
  (PID 685483; first start seeded `kanbyte/kanbyte.env` — verified: 4 keys, no
  secrets, ROOT 200 with NO `/setup` redirect, `/up` 200, 0 non-terminal runs).
  Restart pattern (NEVER `pkill -f`): `pgrep -x kanbyte` → `kill <pid>` →
  `setsid nohup env SERVER_HOST=0.0.0.0 ./target/debug/kanbyte serve > /tmp/opencode/kanbyte-dev.log 2>&1 &`.
  The scheduler sweep is NOT running on dev — do NOT start it without owner
  approval (R7 stall-recovery could respawn agents).
- **Live-leg evidence ACCEPTED by the owner** (2026-12-22, recorded in
  `docs/E2E_FLOW_TEST_PLAN.md` §7): 8/9, the miss is the timebox artifact; D5
  contract verified 4/4 against real agents' output; no investigation.

## TODO — next kanbyte session (in priority order)

### 1. LIVE smoke, Scope A — THE standing TODO (owner-triggered)

The last unproven path combination: dev-server instance + the real OpenCode server
+ real herdr + the live-spawn gate ON. The runbook is ready and already file-tier
(updated at the `d15332a` landing): **`docs/LIVE_SMOKE_RUNBOOK.md`**. WAIT for the
owner's explicit "go" — it is cost-bearing (~5–8 real LLM sessions, 10–20 min) and
requires the owner present to adjudicate (standing rule: owner-triggered +
owner-present, never unsupervised). The old blocker (dev :8000 ran the pre-file-tier
binary) is CLEARED — the redeploy landed 2026-12-24. Execution: baseline strays 0/0
(now truly clean) → provision token (`tickets:write` + `settings:write` +
`agents:write`) → `PUT /api/settings/live_spawn` true (FILE tier — `GET
/api/settings` shows `source: file`; no restart. NOTE: the seeded dev `kanbyte.env`
already carries `live_spawn = true` from the dev `.env`, so A2 is a confirmation,
not a change; A8's `DELETE` drops it to `source: default` — PUT it back or edit the
file if live spawn should stay ON after the smoke) → walk A3–A7 (brief → lifetime
agent `KB-<n> Brief KANBYTE` + BRIEF roster → green light → create-spec → reconnect
test → restart test) → cleanup A8 (soft-delete test tickets, soft-archive EVERY
created session, close herdr workspaces by label, `DELETE /api/settings/live_spawn`,
stray probe 0/0) → report per-step verdicts + actual session cost. Runs are never
hard-deleted (soft history). Abort criteria are in the runbook. Scope B (full
Brief→Done chain, ~20+ sessions) is a demo-day exercise — only after Scope A passes
and only with the owner.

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
- **Known cosmetic items** (park unless they bite): `agent-registry.spec.ts`
  deletes its agent after assigning it, so settings-spec cleanups need lenient
  `.catch()` restores; click-through-checklist row 29's structural description
  predates add-file-driven-config (the stale "db override" wording was fixed in
  `d11d89e`, but the row lacks the source-badge/flush-button mention — the e2e
  suite covers those; a full row-29 refresh is optional).

## Standing rules (binding — full history in the commit messages)

- **NO live agents as a side effect of testing.** Playwright always spawn-off
  (`KANBYTE_LIVE_SPAWN ??= 'false'` guard in playwright.config.ts); the full-flow
  suite's gate-on applies ONLY to its own isolated instance; herdr tests hermetic
  (shim/fakes/dead `HERDR_BIN`) — never touch the owner's real workspaces/tabs.
  Stray counts 0/0 before AND after every test run (herdr `KB-*` tabs + OpenCode
  `KB-*` alive sessions; password `~/.config/opencode/service.json`, basic auth
  `opencode:<pw>` vs `http://127.0.0.1:49374/api/session`, alive = no
  `time.archived`; pagination via `cursor.next`).
- **Coders don't commit to main** — the parent reviews, re-runs gates, commits +
  pushes. Additive commits only. Owner-directed no-delta renames/fixes may land
  directly (the `bc123a1`/`869fd2c` precedent).
- **Settlements/rulings POST to ALL affected lanes with an ack-before-acting
  protocol** — a lane does not act on a ruling until it has acked (the cross-fire
  lesson of the 2026-12-24 arc).
- **`openspec validate --all --strict` green** on any artifact change (currently
  21/21). GLOSSARY **ADD-ONLY** (supersession entries added; existing definitions
  untouched — two owner-approved precision-fix exceptions kept: the "Live spawn"
  fix `34f8dcf`, and the `kanbyte.env` entry's `KANBYTE_ENV` name fix `869fd2c`).
  Flow diagrams pinned/untouched. Landed deltas are NOT rewritten — the only
  exception pattern is a mechanical owner-approved name precision fix (the
  proposal's rename-note pattern).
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
- `docs/LIVE_SMOKE_RUNBOOK.md` — the owner-triggered smoke (TODO #1; file-tier
  semantics since `d15332a`).
- `docs/AGENT_API.md` — the API surface + event vocabulary (§3.7 settings is
  file-tier).
- `docs/DEPLOYMENT.md` — the container + in-project deployment guide (container
  section file-tier since `d11d89e`; the `KANBYTE_ENV`-on-volume persistence
  answer).
- `kanbyte/kanbyte.env.example` — the settings-file format + every key (committed).
- `GLOSSARY.md` — terminology source of truth (add-only).
- `openspec/changes/<name>/` — every change's proposal/design/tasks/specs (all
  remain OPEN per stacking; `tasks.md` carries the reviewer notes).
- `openspec/diagrams/Flow.drawio` — the pinned flow (XML source of truth).