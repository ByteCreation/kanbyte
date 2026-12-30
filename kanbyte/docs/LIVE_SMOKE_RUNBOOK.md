# LIVE_SMOKE_RUNBOOK — the dev-board live-agent smoke

The last unproven path combination: the **dev-server instance** (the deployment the
owner demos from) + the **real OpenCode server** + **real herdr** + the live-spawn
gate ON. Everything else is proven: the machinery hermetically (`e2e/full-flow/`
two-run proof) and real agents against a dedicated instance (the accepted 8/9 live
leg, `E2E_FLOW_TEST_PLAN.md` §7). This smoke closes the loop on the deployment
itself.

**Re-anchored 2026-12-24 to the single-ticket lifecycle** (`868136c`): one
ticket advances Brief→Spec→Tasks→Review→Test→Done IN PLACE on one reference;
one lifetime `{ref} Kanbyte` agent (fixed at acceptance) + `{ref} {Stage}
{ROLE}` rosters; one herdr workspace per ticket; no successor generation;
Done-close archives every live agent + the owning session and closes the
workspace.

**Batch F touch-up 2026-12-30** (relevance review): precondition 6's settings
path renamed (project_dir moved Agent runtime → **Project** group, `08bee09`/
`6bc36e3`; the pane now carries the directory-picker button); owner-present
rule carries the dated overnight-delegation override. Next-minted-ref check:
reference = `KB-{max(db id)+1}` (infra/sqlite/tickets.rs:104) — dev DB holds
KB-1/KB-2 → **KB-3** next = the owner's project_dir workspace = the smoke
docroot (clean D1 alignment). Seed token = WILDCARD scope (middleware:96-100)
→ precondition 4 satisfied.

**Standing rules (binding):**

- **Owner-triggered + owner-present.** The owner adjudicates; never run unsupervised.
  (OVERNIGHT OVERRIDE 2026-12-30: the owner's delegation — HANDOFF "Overnight
  delegation" — covers owner-present + scope choice for this window; Scope A first,
  the abort criteria below still bind.)
- **Cost-bearing.** Real LLM turns. Scope A ≈ 5–8 sessions / 10–20 min; Scope B ≈ 20+
  sessions / 1–2 h. Model/cost follows the dev server's configured model.
- **The gate flips via the settings API, not a restart**: `PUT /api/settings/live_spawn`
  (file tier — kanbyte.env; the gate resolves per use) → `DELETE` clears it back after the run.
  The value is a STRING: body `{"value": "true"}` (a JSON boolean 422s — settings values are
  string-encoded by design, env-file storage).
- **Cleanup is part of the run** (step A8): label-resolved herdr closes, soft-archive
  of every created session, gate off, stray probe 0/0. Runs are NEVER hard-deleted
  (they stay as soft history on the dev DB — the orphaned-runs decision owns those).
- **Generated code stays out of the repo (D1).** Smoke-agent output belongs in
  `~/work/kanbyte-workspaces/<ref>/work/` (convention: that README) — the kanbyte
  tree is read-only during the smoke: assert `git status --porcelain` is UNCHANGED
  before AND after. The app does NOT inject a test workspace at spawn (the
  OpenCode API ignores directory scoping; the connection header names the
  `project_dir` production docroot, not a test workspace) — put the workspace
  path (`~/work/kanbyte-workspaces/<ref>/work/`) in the brief ticket content to
  steer output, and verify where agents write; move/flag any stray output.
- **Abort criteria**: stray agents after cleanup · session count > estimate +50% ·
  app 500s · agent misbehavior · the owner calls it. Stop, clean up, report.

**In-project deployments**: this runbook targets the dev-server instance. If kanbyte
instead runs from a consuming project's `.kanbyte/` vendored subtree
(add-in-project-mode), the D1 workspace base generalizes to
`<project>/.kanbyte/workspaces/<REF>/work/` (gitignored, disjoint from project
code; PRODUCTION agent work → the project repo) — steering unchanged, and the
dev-board walk below is unaffected.

## Preconditions

1. Dev server runs the current binary (`/up` → 200; record the pid).
2. Real OpenCode server reachable (`:49374`; password from
   `~/.config/opencode/service.json` — env-only) and herdr functional.
3. **Stray baseline 0/0** recorded (OpenCode `KB-*` alive sessions; herdr `KB-*`
   workspaces/tabs). If not 0/0, clean up first (the manual fallback, §7 of
   `E2E_FLOW_TEST_PLAN.md`).
4. An API token with `tickets:write` + `settings:write` + `agents:write` scopes is
   provisioned (bootstrap per `AGENT_API.md` auth).
5. The owner is present and has chosen the scope (A recommended first). *(Superseded
   overnight 2026-12-30 by the delegation — the coordinator runs Scope A.)*
6. **`project_dir` is set — HARD gate (the run REFUSES if unset).** The
   config-dependency enforcement (enforce-config-dependencies) refuses
   `POST /api/tickets` with the structured 422 while the essential config is
   unset, so the smoke cannot mint its brief. Verify via `GET /api/settings`
   (the `project_dir` entry resolves non-null) or the `kanbyte.env` file tier;
   if unset, STOP — the owner sets it first (Settings → Project — the Project
   pane carries the native directory-picker button, Batch F — or the board's
   essential-setup dialog).

## Scope A — minimal smoke (recommended)

Verifies spawn + naming + lifetime-agent survival + roster swap + the two recovery
doors on the real deployment. ~5–8 real sessions.

| Step | Action | Verify |
|---|---|---|
| A1 | Baseline: strays 0/0; record the dev board's ticket count + the next minted ref (`KB-<n>`) | notes |
| A2 | `PUT /api/settings/live_spawn` → true | `GET /api/settings` shows `live_spawn` `source: file` |
| A3 | `POST /api/tickets` — brief "LIVE SMOKE A" | lifetime session **`KB-<n> Kanbyte`** exists on the real server (the acceptance rename lands it — `{ref} Kanbyte`, no separate short title); herdr workspace **`KB-<n>`** exists with the lifetime tab; owning run (role `None`) on the ticket; roster session **`KB-<n> Brief BRIEF-REVIEWER`**; events: `ticket_created`, `sub_agent_spawned`, `sub_agent_renamed` (the lifetime acceptance — the rename to `{ref} Kanbyte`) |
| A4 | Green light (`POST KB-<n>/green-light`) | status `green-lit`; `human_green_light` event (actor per the channel used); the lifetime session receives the BRIEF-stage prompt |
| A5 | `POST KB-<n>/create-spec` | the SAME ticket **`KB-<n>`** advances to stage `spec` (status `pending`) **IN PLACE** — no successor ticket, no close; roster **`KB-<n> Spec SPEC-WRITER`** + **`KB-<n> Spec SPEC-REVIEWER`** spawned; `BRIEF-REVIEWER` archived (`sub_agent_archived`, tab closed); **the lifetime agent's tab SURVIVES** and receives the SPEC-stage prompt |
| A6 | **Reconnect**: close the lifetime tab in herdr (or the whole workspace — reconnect re-ensures it) → `POST KB-<n>/reconnect-session` | tab restored in the workspace; `session_recovered {action: "reconnected"}`; retry → **no-op, no duplicate event** (idempotent) |
| A7 | **Restart**: `POST KB-<n>/restart-session` | NEW run (role + **the SAME session name** — D8 name reuse, intentional); a fresh session created; `session_recovered {action: "restarted"}`; the old run record STAYS |
| A8 | **Cleanup**: `DELETE /api/tickets/KB-<n>` (soft → `inactive`; the ONE ticket — no successor to delete); soft-archive EVERY created session (`PATCH /api/session/{id}` `{"archived": true}` — lifetime old+new, BRIEF-REVIEWER, SPEC-*); close herdr workspace `KB-<n>` by label; `DELETE /api/settings/live_spawn` | stray probe **0/0**; `live_spawn` back to its built-in default (`source: default`); the run rows stay (soft history) |
| A9 | Record: per-step verdicts, session count (the cost), anomalies | report to the owner |

## Scope B — full lifecycle (demo-day exercise; only after Scope A passes)

Walk the full Brief→Done lifecycle on **ONE ticket** — the dev board's `KB-<n>`
advances IN PLACE through the six stages (natural issuance — rework branches fire
only if the agents produce findings; do not seed them). At every stage verify:
canonical naming (`{ref} {Stage} {ROLE}`; the lifetime session `{ref} Kanbyte`
persists — the SAME session at every stage), roster swaps (each trigger archives
the OUTGOING roster's sub-agents — Go-on-Tasks swaps the authoring
TASK-BUILDER/TASK-REVIEWER pair for the executing TASK-EXECUTOR/TASK-EXECUTOR-
REVIEWER pair), stage-prompt delivery (agents actually work — heartbeats flow;
the versioned prompt rides the connection header to the lifetime session +
roster), the rework door (optional: `test-outcome` `rework` steps the SAME
ticket back to Tasks carrying lineage-linked todos — no new ticket), and at
**Done** (`test-outcome` `advance` — the only Done site): the Done close (every
live sub-agent archived, the lifetime owning session archived —
`owning_session_archived` — the workspace closed AFTER its tabs; every action on
the Done ticket 409s). Exercise the **launch menu through the UI** during the
walk (the WebUI door). Cleanup as A8 + the board ticket per the owner's
preference (leave as demo data, or soft-delete).

## Verification checklist (both scopes)

- [ ] Lifetime agent spawned at brief, named `{ref} Kanbyte` (fixed at acceptance
      — the acceptance rename lands it; no per-stage rename)
- [ ] Roster sessions named `{ref} {Stage} {ROLE}` (the ticket's CURRENT stage at spawn)
- [ ] Lifetime agent survives EVERY stage transition (its tab persists; each
      trigger delivers that stage's prompt to it)
- [ ] Each stage trigger archives the OUTGOING roster's sub-agents
      (`sub_agent_archived`; herdr tabs close)
- [ ] Scope B only — Done close: `owning_session_archived` logged; workspace
      closed after its tabs; every action on the Done ticket 409s
- [ ] Reconnect restores the tab + logs `session_recovered`; idempotent retry
- [ ] Restart re-pairs, REUSES the session name (D8), old run stays
- [ ] Gate flipped via the settings API (file tier — kanbyte.env) and cleared back after
- [ ] Strays 0/0 after cleanup; no herdr `KB-*` workspaces; no alive `KB-*` sessions
- [ ] kanbyte git tree clean before AND after (porcelain unchanged); any generated
      output confined to `~/work/kanbyte-workspaces/`, never committed
- [ ] Dev board left per the owner's preference; the report delivered

## Cost + time estimates

| Scope | Sessions | Wall time | Notes |
|---|---|---|---|
| A — minimal | ~5–8 | 10–20 min | supervision is polls, not turns; agents take minutes to respond |
| B — full lifecycle | ~12–20 | 1–2 h | one lifetime agent + one roster per stage (six stages, ONE ticket); rework adds respawn waves |
