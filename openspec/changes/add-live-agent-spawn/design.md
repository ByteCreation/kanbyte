# Design

Decisions for wiring the Go trigger to live agent spawn and landing the real herdr adapter. Each decision is bounded; anything beyond is listed as a follow-up at the bottom.

## L1 — Trigger point: the Go endpoint, post-`start_execution`

`POST /api/tickets/{ref}/go` (board-ui R3) is the one endpoint that means "the stage ticket begins execution" — the exact WHEN of agent-integration R2's spawn scenario. Both the UI Go button and the Overseer API hit this single endpoint (design decision 9), so wiring spawn here preserves UI/API parity with zero UI work.

Spawn runs AFTER `PipelineEngine::start_execution` commits (ticket In-progress + `StageTriggered` event). `start_execution` already restricts Go to Tasks/Review/Test tickets — the spawn scope falls out of that, no new stage gate.

## L2 — Spawn sequence (per ticket, inside `LiveSpawnService`)

1. `AgentIntegrationService::archive_previous_stage` (R4, idempotent) — the predecessor's live sub-agents are archived and their tabs closed before the new roster appears.
2. `SessionDriver::create_session` — the owning KanByte agent's OpenCode session (title `<REF> KanByte agent`).
3. `AgentIntegrationService::accept_ticket` (R1) — renames the session to `<REF> <very short title>`, mints the owning `AgentRun` (role `None`, `opencode_session_id` persisted), opens the owning herdr tab, logs `SubAgentRenamed`. Idempotent on an existing owning run.
4. `AgentIntegrationService::spawn_roster` (R2/R3) — one sub-agent per roster role, named `<REF> <ROLE-IN-CAPS> <name>`, each on its own tab just after the owning agent's; thinking policy + recorded fallback as specced.
5. `SessionDriver::send_prompt` — the stage's latest versioned prompt (`StagePromptStore::current(stage)`), prefixed with a connection header (L6) so the agent knows the API base + token.

The owning session's short title (step 3) is derived deterministically from the ticket title (first words, truncated — no LLM call): reproducibility over charm for a machine-derived name.

## L3 — Roster mapping: ticket stage → `RosterKey`

The module docs leave "Stage → RosterKey mapping … with the caller (Phase E)" — this change is that caller. Mapping follows the agent-integration R3 table literally:

| Ticket stage on Go | RosterKey | Roles |
|---|---|---|
| Tasks | `Tasks` | TASK-BUILDER, TASK-REVIEWER |
| Review | `ExecuteReview` | REVIEWER-BUILDER, REVIEWER-REVIEWER |
| Test | `ExecuteTest` | TEST-BUILDER, TEST-REVIEWER |

`RosterKey::Brief` / `Spec` belong to the generation-gated stages (green-light → create-spec → create-tasks), which have no execution phase and no Go button — they are not wired here. `RosterKey::ExecuteTasks` (TASK-EXECUTOR context) is the Tasks ticket's SECOND roster context: the lane-4 task-execution contract runs within the Tasks ticket's In-progress phase under owning-agent coordination, after tasking-out has produced the todo list. There is no second app-side trigger for it yet — recorded as a follow-up, not silently dropped.

## L4 — Idempotency guard

Spawn is attempted only when the ticket has NO agent runs yet. A retried Go (ticket already In-progress, or runs already exist) is a no-op for spawn: `start_execution` is already idempotent, and this guard keeps `spawn_roster` from duplicating a roster on retry. `accept_ticket`'s own idempotency remains as a second line of defence.

## L5 — Flag: `KANBYTE_LIVE_SPAWN` (default off)

A spawned agent is a real OpenCode session doing real LLM work on this node. The flag makes that cost explicit and keeps feature tests hermetic (tests never reach the live OpenCode server on a dev machine where one is reachable). Off (default): Go behaves exactly as before — state machine + event only. On: the L2 sequence runs.

## L6 — Connection header + seed token + heartbeat guidance

The seeded stage prompts say "Interact with the KanByte API" but carry no connection info. The delivered prompt is prefixed with a header: API base URL (`KANBYTE_API_BASE`, default `http://127.0.0.1:8000/api`) + the seed token (`KANBYTE_SEED_TOKEN`, env-only per E-1a/N2). If the seed token is unset, the header ships without it and a `tracing::warn` records that the agent cannot authenticate. Prompt-embedded token: the session is local and trusted, the token's source is env-only — documented trade-off; per-run scoped-token minting is a follow-up.

The header also carries **heartbeat guidance** (review finding 2): the owning `AgentRun` id + the `POST /api/agent-runs/{id}/heartbeat` endpoint, and the roster run ids ("heartbeat them as you drive them"). Without this, a spawned run can never satisfy agent-integration R6 ("agent runs SHALL write heartbeats while active") — the minute sweep would mark every spawned run stalled after `HEARTBEAT_TIMEOUT_SECONDS` and enter nudge/regenerate on a healthy agent. The run ids are known at spawn time (`accept_ticket` / `spawn_roster` return them); there is no run-discovery GET endpoint, so the header is the only delivery path.

## L7 — Fail-soft + `AgentSpawnFailed`

Any adapter failure during spawn (OpenCode unreachable, herdr absent, driver error) does NOT fail the Go request: `start_execution` has already committed the transition, and kanbyte's doctrine for external-agent effects is fail-soft (delivery.rs contract). The failure is audited as a new `AgentSpawnFailed` event on the ticket History (additive `EventKind` variant; `mapping.rs` updated both directions) + `tracing::warn`. The supervisor's stall machinery then has no run to watch — the event is the audit trail.

## L8 — Real herdr adapter (`src/infra/herdr`, closes G3)

Implements `app::domain::herdr::Herdr` (sync, infallible trait) against the herdr CLI (`HERDR_BIN`, default `herdr` on PATH):

- `open_tab(session_name)` → `herdr tab create --label <session_name> --no-focus`; parse `result.tab.tab_id` from the JSON reply; register it under the next `u64` in an internal registry; return `HerdrTabId(u64)`.
- `close_tab(tab)` → registry lookup → `herdr tab close <tab_id>`; deregister. Unknown/double-close (archive_previous_stage calls both `archive_session` AND `close_tab` on the same tab) → warn + no-op.
- `archive_session(session_name)` → **stateless** (review finding 1): `herdr tab list` → close every tab whose `label` equals the session name. The registry cannot serve this — `RealHerdr` is constructed per `try_spawn`, so the next stage's adapter has an empty registry; label matching via `tab list` works across requests. (An earlier draft kept archive registry-based; that leaked previous-stage tabs forever.)
- Fail-soft throughout (the trait cannot return errors): herdr server down / parse failure → `tracing::warn` + synthetic id / no-op. The app stays runnable without herdr (design decision 7); the stub in `tests/herdr_adapter_swap.rs` stays as the test double.

herdr tab ids are strings (`w7:t2`) while `HerdrTabId` is `u64` — the registry is the mapping; it lives in the adapter (stateful `&mut self`), never in the domain.

## Follow-ups (recorded, not dropped)

1. `ExecuteTasks` mid-ticket roster trigger (L3) — second spawn context for the Tasks ticket's execution phase.
2. Agent-side roster spawn endpoints (the seeded prompts' literal reading) if app-side spawn proves insufficient.
3. Per-run scoped tokens instead of the seed token in the connection header (L6).
4. herdr workspace per ticket (tabs currently land in herdr's default workspace).
5. Docker/H-phase items (foundation tasks 1.3/1.5) — unchanged, docker-gated.