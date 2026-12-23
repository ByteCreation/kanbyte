# LIVE_SMOKE_RUNBOOK — the dev-board live-agent smoke

The last unproven path combination: the **dev-server instance** (the deployment the
owner demos from) + the **real OpenCode server** + **real herdr** + the live-spawn
gate ON. Everything else is proven: the machinery hermetically (`e2e/full-flow/`
two-run proof) and real agents against a dedicated instance (the accepted 8/9 live
leg, `E2E_FLOW_TEST_PLAN.md` §7). This smoke closes the loop on the deployment
itself.

**Standing rules (binding):**

- **Owner-triggered + owner-present.** The owner adjudicates; never run unsupervised.
- **Cost-bearing.** Real LLM turns. Scope A ≈ 5–8 sessions / 10–20 min; Scope B ≈ 20+
  sessions / 1–2 h. Model/cost follows the dev server's configured model.
- **The gate flips via the settings API, not a restart**: `PUT /api/settings/live_spawn`
  (file tier — kanbyte.env; the gate resolves per use) → `DELETE` clears it back after the run.
- **Cleanup is part of the run** (step A8): label-resolved herdr closes, soft-archive
  of every created session, gate off, stray probe 0/0. Runs are NEVER hard-deleted
  (they stay as soft history on the dev DB — the orphaned-runs decision owns those).
- **Generated code stays out of the repo (D1).** Smoke-agent output belongs in
  `~/work/kanbyte-workspaces/<ref>/work/` (convention: that README) — the kanbyte
  tree is read-only during the smoke: assert `git status --porcelain` is UNCHANGED
  before AND after. The app does NOT yet inject a workspace at spawn (the OpenCode
  API ignores directory scoping; agents land in the service server's default project
  and the spawn prompt carries no workspace line) — until that fix lands, either put
  the workspace path in the brief ticket or verify where agents write, and move/flag
  any stray output.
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
5. The owner is present and has chosen the scope (A recommended first).

## Scope A — minimal smoke (recommended)

Verifies spawn + naming + lifetime-agent survival + roster swap + the two recovery
doors on the real deployment. ~5–8 real sessions.

| Step | Action | Verify |
|---|---|---|
| A1 | Baseline: strays 0/0; record the dev board's ticket count + the next minted ref (`KB-<n>`) | notes |
| A2 | `PUT /api/settings/live_spawn` → true | `GET /api/settings` shows `live_spawn` `source: file` |
| A3 | `POST /api/tickets` — brief "LIVE SMOKE A" | lifetime session **`KB-<n> Brief KANBYTE`** exists on the real server; herdr workspace **`KB-<n>`** exists with the lifetime tab; owning run (role `None`) on the ticket; roster session **`KB-<n> Brief BRIEF-REVIEWER`**; events: `ticket_created`, `sub_agent_spawned`, `sub_agent_renamed` (the lifetime acceptance — divergence-3 accept shape) |
| A4 | Green light (`POST KB-<n>/green-light`) | status `green-lit`; `human_green_light` event (actor per the channel used) |
| A5 | `POST KB-<n>/create-spec` | **`KB-<n+1>` Spec** generated, `KB-<n>` closed; roster **`KB-<n+1> Spec SPEC-WRITER`** + **`… SPEC-REVIEWER`**; `BRIEF-REVIEWER` archived (`sub_agent_archived` — R4 swap); **the lifetime agent's tab SURVIVES** (R4 invariant) |
| A6 | **Reconnect**: close the lifetime tab in herdr (or the whole workspace — reconnect re-ensures it) → `POST KB-<n>/reconnect-session` | tab restored in the workspace; `session_recovered {action: "reconnected"}`; retry → **no-op, no duplicate event** (idempotent) |
| A7 | **Restart**: `POST KB-<n>/restart-session` | NEW run (role + **the SAME session name** — D8 name reuse, intentional); a fresh session created; `session_recovered {action: "restarted"}`; the old run record STAYS |
| A8 | **Cleanup**: `DELETE /api/tickets/KB-<n>` + `KB-<n+1>` (soft); soft-archive EVERY created session (`PATCH /api/session/{id}` `{"archived": true}` — lifetime old+new, BRIEF-REVIEWER, SPEC-*); close herdr workspaces `KB-<n>`/`KB-<n+1>` by label; `DELETE /api/settings/live_spawn` | stray probe **0/0**; `live_spawn` back to its built-in default (`source: default`); the run rows stay (soft history) |
| A9 | Record: per-step verdicts, session count (the cost), anomalies | report to the owner |

## Scope B — full chain (demo-day exercise; only after Scope A passes)

Walk a full Brief→Done chain on the dev board (~11 tickets, natural issuance —
rework branches fire only if the agents produce findings; do not seed them). At
every stage verify: canonical naming (`{ref} {ticket type} {ROLE}`), roster swaps
(incl. the ExecuteTasks swap-archival on the authored Tasks ticket — Fix 2), the
lifetime agent's survival (R4), stage-prompt delivery (agents actually work —
heartbeats flow), and at **Done**: chain close (every session archived, workspaces
closed, every action on the Done ticket 409s). Exercise the **launch menu through
the UI** during the walk (the WebUI door). Cleanup as A8 + the board tickets per
the owner's preference (leave as demo data, or soft-delete).

## Verification checklist (both scopes)

- [ ] Lifetime agent spawned at brief, named `{ref} Brief KANBYTE`
- [ ] Roster sessions named `{ref} {ticket type} {ROLE-DISPLAY-NAME}`
- [ ] Lifetime agent survives stage advances (R4 — its tab persists)
- [ ] Roster swap archives the outgoing pair (`sub_agent_archived`)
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
| B — full chain | ~20+ | 1–2 h | one roster per stage + the lifetime agent; rework adds tickets |
