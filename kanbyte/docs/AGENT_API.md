# Agent API

How to drive kanbyte as an agent — the teaching doc for the Overseer Agent
and the KanByte agents (build-plan E5; task 5.5; api-parity R3). kanbyte is
**one state, two doors**: every capability in the Web UI is ONE parity
endpoint here, and every endpoint is either a UI control's parity endpoint or
a documented agent-API-only capability. There is no privileged human-only
path (api-parity R4).

> **Change discipline (api-parity R3):** this document is the contract for
> the API surface. **Update it in the same change as every API change** —
> new endpoint, new scope, changed body/response/guard, new event kind. The
> parity matrix ([`parity-matrix.md`](parity-matrix.md)) is updated in the
> same change too, and the E-gate coverage check
> (`tests/parity_matrix_coverage.rs`) fails the build if they drift from
> `src/routes/api.rs`.

- **Parity matrix** (control → endpoint → pre-state → delta → events →
  actor → contract-test): [`parity-matrix.md`](parity-matrix.md)
- **Route surface**: `src/routes/api.rs` (48 routes: 47 scoped + the
  framework demo `GET /api/version`)
- **Base URL**: `http://<host>:<port>/api` (dev: `:8000`; container
  deployments: the `KANBYTE_PORT` published port — see
  [`DEPLOYMENT.md`](DEPLOYMENT.md))

## 1. Conventions

### 1.1 References vs database ids

- **`KB-{n}` — the unique reference**: the stable, human-readable ticket
  identifier (GLOSSARY "unique reference"). Used in every ticket URL path,
  in agent session names (the lifetime agent `{ref} KANBYTE`, a stage agent
  `{ref} {stage} {ROLE}` — GLOSSARY "Session naming"), and in event details.
  Minted by the persistence layer at ticket creation — never supplied by the
  caller, and unchanged across the ticket's whole life (the ticket never
  changes reference — every stage advances on the one reference).
- **`db_id` — the database integer**: always present on the ticket resource.
  Shown on the Done card and at the bottom of the History dropdown for direct
  database lookup (ticket-lifecycle R6; history-and-event-log R2). Agent-run
  ids are database integers too (`POST /api/agent-runs/{id}/heartbeat`).
- **`todo-{n}` — the unique todo id**: globally unique, never reused,
  preserved across all ticket versions and the full history
  (artifacts-and-todos R2). Used in todo URL paths and event details;
  rework lineage points finding todos to their rework todos by this id.

### 1.2 Idempotency — retries never duplicate

Every mutating endpoint is safe to retry; a retried transition returns the
already-completed result without duplicating tickets, artifacts, or events:

- `green-light` on a green-lit ticket: no-op, the gate event is not
  duplicated.
- `create-spec` / `create-tasks` / `go` after success: return the
  already-advanced / already-started ticket.
- `DELETE /api/tickets/{reference}` on an `inactive` ticket: idempotent.
- `execution-complete` after the ticket advanced to Review: idempotent.
- Token revocation: idempotent (the first revocation time is kept).
- Refused attempts (gate or precondition) log ONE refusal event per attempt
  and never change state.

### 1.3 Actor channels — how attribution works

Every event records the **actor channel** of the request that caused it
(history-and-event-log R1). The scoped-token middleware
(`src/http/middleware/scoped_token_auth.rs`) resolves the caller once per
request and the channel travels with it into every service call:

| Channel | String | Who |
| --- | --- | --- |
| HumanUi | `human-UI` | No bearer token — the Web UI path (single user, no login; gap G5) |
| OverseerAgent | `Overseer-Agent` | The seeded bootstrap token, or a scoped token declaring `actor:overseer-agent` |
| KanByteAgent | `KanByte agent` | A scoped token declaring `actor:kanbyte-agent` — or declaring NO channel (the default: the KanByte agent is the primary API consumer) |
| Auto | `auto` | System auto-advance (ungated stage completion — pipeline-orchestration R4) |

The parity invariant (api-parity R2): the SAME action via the UI path (no
token) and via the agent API path (token) hits the same route, handler, and
service — the recorded actor is the ONLY difference. The dual-path contract
harness (`tests/contract/parity.rs`) proves it for the mandated scenarios
plus the adjudicated update-prompt channel (stage trigger, todo pause,
update prompt); see
[`parity-matrix.md` § Contract harness](parity-matrix.md#contract-harness-the-dual-path-comparison).

### 1.4 Timestamps and the event log

All timestamps are UTC. The event log is **append-only** — events are never
edited or deleted (history-and-event-log R1). The log is the source of truth
for History, the SSE stream, and audits; live message delivery (below) is
best-effort ABOVE the log and never changes its shape.

## 2. Authentication and scoped tokens

### 2.1 How auth resolves

Every `/api` route runs `authenticate_scoped_token`
(`src/routes/api.rs`):

1. **No bearer token** ⇒ the `human-UI` channel with every scope (the Web UI
   is a thin client over the same parity endpoints — design decision 9).
2. **Seeded bootstrap token** (exact match on the `KANBYTE_SEED_TOKEN`
   config value) ⇒ full scope (`*`), `Overseer-Agent` channel; never stored
   in the database.
3. **Stored scoped token** (exact match on the `agent_tokens` table) ⇒ its
   declared scopes + channel. **Revoked ⇒ 401. Invalid ⇒ 401.**
4. Each route then requires its resource scope (`require_scope`):
   insufficient scope ⇒ **403**.

Send the token as `Authorization: Bearer <token>`.

### 2.2 Scope vocabulary

Resource scopes (the `require_scope` vocabulary,
`src/application/tokens.rs`):

| Scope | Grants |
| --- | --- |
| `tickets:read` | ticket list/get, board, history timeline, artifact reads, the SSE event stream |
| `tickets:write` | ticket create/update/soft-delete/restore, green light, the review-prompt and update-prompt channels |
| `pipeline:trigger` | create-spec, create-tasks, go, brief-restart, review-outcome, test-outcome, execution-complete |
| `todos:read` | the todo list |
| `todos:write` | todo creation, description update, update-status, pause, resume, send-message |
| `tokens:admin` | token issuance, listing, revocation |
| `prompts:read` | stage-prompt reads (`GET /api/prompts` / `GET /api/prompts/{stage}` — the resolved content + `project`/`default` source + the stage model (`null` when unset) per stage; add-stage-prompt-files) |
| `prompts:write` | stage-prompt writes (`PUT /api/prompts/{stage}` — write the project's prompt file (content + the optional `model` pin); `POST /api/prompts/{stage}/restore-default` — copy the stock content into it (content-only — the model is preserved); add-stage-prompt-files) |
| `runs:write` | the agent heartbeat endpoint |
| `settings:read` | the settings listing (`GET /api/settings` — every registry item resolved; secrets valueless) + the model discovery proxy (`GET /api/models` — the OpenCode server's model listing + default, add-file-driven-config D8) |
| `settings:write` | settings entry writes (`PUT`/`DELETE /api/settings/{key}` — the kanbyte.env file tier; secret keys stay env-only) + the config-cache flush (`POST /api/settings/flush-cache` — re-reads a hand-edited kanbyte.env) |
| `agents:read` | the agent registry listing (`GET /api/agents` — every entry, disabled included) |
| `agents:write` | agent registry writes (`POST /api/agents`, `PATCH`/`DELETE /api/agents/{name}`) |

Special entries:

- `*` — the wildcard: grants every resource scope.
- `actor:overseer-agent` / `actor:kanbyte-agent` — reserved **channel
  declarations** (not resource scopes): they attribute the token's actor. No
  declaration ⇒ the `KanByte agent` default.

A token's scopes array mixes both kinds freely; every entry is validated at
issuance (an unknown entry ⇒ **422** — a typo'd scope would otherwise mint a
silently useless token).

### 2.3 Issuing, listing, and revoking tokens

- `POST /api/tokens` — `{"name": "...", "scopes": ["tickets:write",
  "pipeline:trigger", "actor:overseer-agent"]}` → **201** with the token
  resource INCLUDING its `token` value — **the ONLY response that ever shows
  the value** (minted with the OS CSPRNG). Store it now; it is never
  re-surfaced.
- `GET /api/tokens` — every issued token, oldest first, **value-free**
  (`id`, `name`, `scopes`, `created_at`, `revoked_at`).
- `DELETE /api/tokens/{id}` — revoke (idempotent; the first revocation time
  is kept). Revoked tokens authenticate as invalid (401) from then on.

Bootstrap: the seeded config token (below) or the `human-UI` channel carries
the `tokens:admin` reach to issue the first properly scoped tokens;
thereafter tokens administer tokens.

### 2.4 The seeded bootstrap token (`KANBYTE_SEED_TOKEN`) — secrets hygiene (N2)

The seed token is the bootstrap credential: when set, a request bearing the
exact value authenticates with the **wildcard scope as the Overseer-Agent
channel**. It is **not stored in the database** — clearing the env var
revokes it (API revocation does not apply to it).

**Convention (reviewer N2 — binding):** sourced from the **environment or
gitignored config ONLY, never committed**. `.env` is gitignored; `.env.example`
and tests carry fake placeholders only. Provide it like this:

```sh
# shell (never write the real value into a committed file):
export KANBYTE_SEED_TOKEN="<paste-your-bootstrap-secret-here>"

# or in the gitignored .env / container environment:
# KANBYTE_SEED_TOKEN=<paste-your-bootstrap-secret-here>
```

Placeholder only — the real value is never an example, never a fixture,
never in git history. Unset (or empty) ⇒ the seed value is not a credential
at all. The config section is `KanbyteAuth` (`src/config/services.rs`);
the middleware compares the request bearer value against it.

### 2.5 Outbound OpenCode credentials (`OPENCODE_PASSWORD`) — live delivery

The review-prompt, update-prompt, and todo send-message endpoints record their
`MessageInjected` event (the parity source of truth — unchanged shape) and
then ALSO deliver the message to the ticket's owning KanByte agent when there
is one to deliver to (an Active owning run carrying its OpenCode session id)
— best-effort, **fail-soft by contract**: no owning run, no session, run not
active, or OpenCode unreachable NEVER fails the request; a failed attempt is
logged at warn level.

Live delivery authenticates against the OpenCode server with the
`OPENCODE_PASSWORD` env var (fallback `OPENCODE_SERVER_PASSWORD`) — env-only
per N2, never committed; a missing password fails closed with a clear error
instead of guessing. Config: `OPENCODE_API_URL` /
`OPENCODE_TIMEOUT_SECONDS` (`src/config/services.rs`; see `.env.example`).

### 2.6 Error contract

| Status | Meaning |
| --- | --- |
| 401 | invalid or revoked token; request not authenticated |
| 403 | the token lacks the route's scope |
| 404 | unknown ticket / todo / run / artifact / setting key / agent name (including secret keys — they are not configurable, add-settings-page D5) — except the todo description edit, which refuses an unknown todo with **422** (§3.5) |
| 409 | **Done is terminal** — no action is accepted on a Done ticket (ticket-lifecycle R5); also state conflicts (restore of an active ticket, green light on a non-Pending Brief) |
| 422 | validation failure or a refused action (gate refusal, wrong stage, unknown status/outcome, record-only todo, dependency-blocked todo, inactive ticket, rework without summary/findings, description edit on an unknown todo, an unknown prompt stage, a prompt write with `project_dir` unset — the prompts live in the project's files — or an invalid stage model (the registry's ONE pin rule), §3.4, an invalid settings value — the reason names the key's rules, §3.7; an invalid agent registry field — duplicate name / bad pin or icon shape, §3.8; an `agent.default_assigned` value outside the enabled pool) — the engine logs a `stage_action_refused` event for gate/precondition refusals |

## 3. Endpoint reference

Every endpoint below is a parity endpoint unless marked agent-API-only (the
trigger mapping is in [`parity-matrix.md`](parity-matrix.md) § Reverse
coverage). Shapes: a ticket is `{db_id, reference, title, description, stage,
status, tags, assigned_agent}` (`stage`: `brief|spec|tasks|review|test|done`;
`status`: `pending|green-lit|in-progress|done|inactive`;
`assigned_agent`: a registry agent name or `null`); the compact todo is
`{db_id, id, status}` (`status`: `future|in-progress|complete|paused|record-only`).

### 3.1 Tickets

| | |
| --- | --- |
| `GET /api/tickets` | **tickets:read** — every ticket (inactive included; the board filters). → `{tickets: [...]}` |
| `POST /api/tickets` | **tickets:write** — creates the opening Brief through the pipeline engine (the ticket's first stage; ticket-lifecycle R1). Body `{title (required, ≤255), description (required), tags (default [])}`. → **201** `{ticket}` (stage `brief`, status `pending`). The reference is minted, never supplied. With `KANBYTE_LIVE_SPAWN=on`, also spawns the ticket's **lifetime owning agent** (`{ref} KANBYTE` — owning `AgentRun` + session + herdr tab in the ticket's ONE workspace) alongside the BRIEF roster (BRIEF-REVIEWER) — align-agent-lifecycle; gated, fail-soft, never affects this response (§3.2). |
| `GET /api/tickets/{reference}` | **tickets:read** — one ticket. → `{ticket}`. 404 unknown. |
| `PATCH /api/tickets/{reference}` | **tickets:write** — content update. Body: every field optional (`title`, `description`, `tags`), at least one required. → `{ticket}`. 422 empty update / inactive ticket (restore first); 409 Done. |
| `DELETE /api/tickets/{reference}` | **tickets:write** — the CONFIRMED soft delete (ticket-lifecycle R4): status → `inactive` + `ticket_soft_deleted` event; never hard-deletes. The UI confirm popup is client-side — dismissing it never calls this endpoint. Idempotent on `inactive`. → `{ticket}`. 409 Done. |
| `POST /api/tickets/{reference}/restore` | **tickets:write** — agent-API-only: returns an `inactive` ticket to active + `ticket_restored` event. → `{ticket}`. 409 unless inactive. |
| `POST /api/tickets/{reference}/review-prompt` | **tickets:write** — the Review-link channel (board-ui R4/F8): a central prompt to the owning KanByte agent to review/edit the ticket. Body `{message (required)}`. → `{ticket}`; logs `message_injected` + best-effort live delivery (§2.5). 409 Done; 422 inactive. |
| `POST /api/tickets/{reference}/update-prompt` | **tickets:write** — the Update control's channel (board-ui R3/F3): a prompt to the agent executing this ticket (Tasks/Review/Test cards) — distinct from the review-prompt channel (R4 is a review/edit request): the event carries the update-specific detail. Body `{message (required)}`. → `{ticket}`; logs `message_injected` ("update prompt to the executing agent: …") + best-effort live delivery (§2.5). 409 Done; 422 inactive / empty message. |
| `POST /api/tickets/{reference}/assign-agent` | **tickets:write** — the board's Assign control (add-agent-registry): sets or clears the ticket's assigned agent. Body `{agent (required; "" or absent unassigns)}` — the name must exist in the registry (§3.8). → `{ticket}` (carries `assigned_agent`); logs `agent_assigned` (`{agent, previous}`) on the ticket's History. Idempotent — an unchanged assignment stands as-is, no second event. 404 unknown ticket / unknown agent name; 409 Done. |
| `POST /api/tickets/{reference}/reconnect-session` | **tickets:write** — the launch menu's Reconnect (add-session-recovery): restores the binding of the run's still-available OpenCode session — its herdr tab (re)opens in the ticket's workspace and attaches to the run; NO new session, NO prompt. Body `{run_id (optional; absent ⇒ the ticket's OWNING run)}`. → `{run}` (the run summary: `{db_id, role, session_name, status, has_tab, has_session, owning}`); logs `session_recovered` (`{action: "reconnected", run_id, session_id}`) on the ticket's History. Idempotent on an already-bound run (no duplicate tab, no duplicate event). 404 unknown ticket/run or a run belonging to another ticket; 409 Done / run without a session / UNAVAILABLE session (availability is probed server-side — the UI then offers restart); 422 inactive. |
| `POST /api/tickets/{reference}/restart-session` | **tickets:write** — the launch menu's Start-new-session (add-session-recovery): a fresh OpenCode session re-paired to the ticket as a NEW run record carrying the ticket history (the supervisor's regeneration pattern) + its herdr tab (fail-soft — the re-pairing stands); the old run record STAYS. Body `{run_id (optional; absent ⇒ the owning run), model (optional — the registry's `providerID/modelID` rule; absent ⇒ the pin chain: assigned agent → default assigned → global → server default)}`. → `{run}` (the NEW run's summary); logs `session_recovered` (`{action: "restarted", run_id, session_id, model?}`) on the ticket's History. The restarted run REUSES the run's session name (add-session-recovery D8 — name reuse is intentional; runs are looked up by id/ticket-reference/role, never by name). 404 unknown ticket/run or a foreign run; 409 Done; 422 inactive / malformed model. |

### 3.2 Pipeline triggers, the gate, and stage outcomes

| | |
| --- | --- |
| `POST /api/tickets/{reference}/green-light` | **tickets:write** — the human green-light gate (board-ui R5; pipeline-orchestration R2). Pre: Pending Brief. → `{ticket}` (status `green-lit`); logs `human_green_light`; idempotent. 409 non-Pending-Brief; 422 non-Brief. |
| `POST /api/tickets/{reference}/create-spec` | **pipeline:trigger** — advances the ticket to the Spec stage IN PLACE (no successor ticket, no close). GATED: without the green light ⇒ **422 + `stage_action_refused` event** (gated stops are never auto-recovered). → `{ticket}` (the same ticket, stage `spec`, status `pending`). 409 Done; 422 non-Brief. Idempotent. |
| `POST /api/tickets/{reference}/create-tasks` | **pipeline:trigger** — advances the ticket to the Tasks stage IN PLACE (ungated). → `{ticket}` (the same ticket, stage `tasks`, status `pending`). 409 Done; 422 non-Spec. Idempotent. |
| `POST /api/tickets/{reference}/go` | **pipeline:trigger** — starts the current stage's execution (board-ui R3): marks the ticket `in-progress` while its stage's execution runs. Tasks/Review/Test only. → `{ticket}`; logs `stage_triggered`. 422 non-executable stage; 409 non-Pending. Idempotent while in-progress. With `KANBYTE_LIVE_SPAWN=on`, also triggers the live agent spawn below — fail-soft, never affects this response. |
| `POST /api/tickets/{reference}/brief-restart` | **pipeline:trigger** — the Brief action (ticket-lifecycle R7): RESETS the SAME ticket to the Brief stage (status `pending`), preserving its full history — the event log and every versioned artifact stay intact — and appending a fresh Brief artifact version seeded with the learnings. No new ticket. Body `{learnings (required)}`. → **201** `{ticket}` (the same ticket, stage `brief`). 409 Done. |
| `POST /api/tickets/{reference}/review-outcome` | **pipeline:trigger** — agent-API-only: the Review-stage decision (pipeline-orchestration R3). Body `{outcome (required: "advance" \| "rework"), summary?, findings? (todo ids)}`. `advance` ⇒ the ticket advances to the Test stage IN PLACE; `rework` ⇒ the ticket steps BACK to Tasks IN PLACE on the same reference (the Tasks artifact gains a version seeded with `summary`; every finding todo gains a lineage-linked todo; `findings` non-empty required; the ticket lands `in-progress`). → `{ticket}` (the same ticket). 409 Done; 422 wrong stage / unknown outcome / rework without summary or findings. |
| `POST /api/tickets/{reference}/test-outcome` | **pipeline:trigger** — agent-API-only: the Test-stage decision. Same body. `advance` ⇒ the ticket lands the **Done stage — born terminal** (ticket-lifecycle R5; there is no separate "Done ticket"); `rework` ⇒ the ticket steps BACK to Tasks IN PLACE carrying the failed-test findings (a stepped-back ticket re-runs the full forward path — a test failure does not skip Review). 409 Done; 422 wrong stage / invalid outcome. |
| `POST /api/tickets/{reference}/execution-complete` | **pipeline:trigger** — agent-API-only: the auto-advance driver (pipeline-orchestration R4). Reports the Tasks-stage execution complete; refused (**422 + `stage_action_refused`**) while any actionable todo is incomplete or the ticket has no artifact. On success the ticket advances to the Review stage IN PLACE with actor `auto` (the whole transition carries the auto channel). → `{ticket}` (the same ticket, stage `review`). 409 Done; 422 non-Tasks. Idempotent. |

**Live agent spawn** (add-live-agent-spawn, retargeted by align-agent-lifecycle).
With `KANBYTE_LIVE_SPAWN=on` (off by default — a spawned agent is real LLM work
on this node, so the cost stays explicit), spawns run AFTER the transition
commits and are **fail-soft by contract**: any adapter failure (OpenCode
unreachable, herdr absent) is audited as an
`agent_spawn_failed` event on the ticket + warned — the response never changes.

The ticket has ONE **lifetime owning agent** (align-agent-lifecycle): the owning
OpenCode session (`{ref} KANBYTE` — the ticket's one reference + the KANBYTE
role; the name is fixed at acceptance, no per-stage churn), its herdr
tab in the ticket's ONE workspace, and the owning `AgentRun` (role `None`) —
spawned at **brief creation** (§3.1) alongside the BRIEF roster. It survives
EVERY stage transition; a ticket without one (pre-change / gate-off history)
gets one lazily ensured at the first gated trigger. Every stage trigger
delivers its stage prompt to THAT session behind a **connection
header** (the project-committed file over the embedded stock —
add-stage-prompt-files; resolution can never fail with an unseeded store):
green light (BRIEF prompt), create-spec (SPEC), create-tasks
(TASKS), and Go (the executed work's execution brief — keyed to the stage
the work produces, so the work reaches its designated specialist: Go on Tasks
delivers the TASK-EXECUTOR brief, Review the REVIEWER-BUILDER brief, Test the
TEST-BUILDER brief) — the header carries the API base
(`KANBYTE_API_BASE`), the `Authorization: Bearer` line the spawned agent
authenticates with when `KANBYTE_SEED_TOKEN` is set (§2.4), and the
**heartbeat guidance** for the runs the spawn minted (the lifetime run's id +
its `POST /api/agent-runs/{id}/heartbeat` endpoint, plus the roster run ids —
agent-integration R6: the supervisor sweep marks silent runs stalled, so the
agent must be told how to keep its runs alive).

Each trigger also spawns the stage's **roster** on its own tabs, parented by
the lifetime session and landing in the ticket's ONE herdr workspace
(`sub_agent_spawned` per sub-agent): create-spec → SPEC-WRITER/SPEC-REVIEWER
(swapping out the BRIEF-REVIEWER — the outgoing roster's sub-agents archive
first, herdr tabs close + sessions soft-archive), create-tasks → TASK-BUILDER/
TASK-REVIEWER (authoring), Go → the stage's execute roster (Tasks →
TASK-EXECUTOR/TASK-EXECUTOR-REVIEWER, Review → REVIEWER-BUILDER/REVIEWER-
REVIEWER, Test → TEST-BUILDER/TEST-REVIEWER). The model pin resolves through
the **pin chain** (§3.8): the ticket's assigned agent's pin →
`agent.default_assigned`'s pin → the global `opencode_model` → the server
default. Spawns are **idempotent** (a ticket that already has a live roster
for the stage skips it — a retried trigger never duplicates it; the lifetime
run is minted once per ticket).

**Ticket close at Done** (align-agent-lifecycle). When the ticket lands Done
(`test-outcome` `advance` — the only Done site), the Done close removes every
live agent of the ticket from tab/group/OpenCode, in order: every live stage
roster — the final stage's included (stage advance archives the OUTGOING
roster, never the stage's own) — each sub-agent's herdr tab closed + handle
cleared + OpenCode session soft-archived (the same archival mechanism as
stage advance), then the lifetime owning agent (its owning run's session
soft-archived + tab closed + handle cleared, logged as one
`owning_session_archived` event), and the ticket's herdr workspace AFTER the
tabs are gone (label-resolved by the ticket's reference — this supersedes the
never-close-workspaces reading, scoped to Done; every non-Done ticket's
workspace stays open as the organization surface). Fail-soft per item (warned,
the rest still attempted — the transition's own response and events stand
either way) and idempotent (an archived run is stamped `Completed` and
archived sub-agents leave the ticket's live roster, so a retried Done close
skips completed work; archived sessions are never hard-deleted). No new scope
or endpoint — it rides the existing `test-outcome`.

### 3.3 Artifacts (read-only)

| | |
| --- | --- |
| `GET /api/tickets/{reference}/artifact` | **tickets:read** — the ticket's CURRENT artifact version (versions are immutable; "current" is the last of the log). → `{artifact: {version, content}}`. 404 unknown ticket / no artifact yet. |
| `GET /api/tickets/{reference}/artifact/versions` | **tickets:read** — the append-only version log, oldest first (artifacts-and-todos R1). → `{versions: [{version, content}, ...]}`. Empty list when none yet. |

### 3.4 Stage prompts (project-committed files; dual-path resource)

The stage prompts live in the PROJECT's committed files —
`<project_dir>/kanbyte/prompts/<stage>.md` — with kanbyte's embedded stock
files as fallback (add-stage-prompt-files). Resolution is uncached: a
hand-edited or git-pulled file reaches the next trigger with no restart and
no cache flush. The project's git history IS the version log (the DB version
log is retired — no versions endpoint). The Settings "Prompts" section
and agents travel these same endpoints (no human-only path).

The per-stage MODEL (refine-settings-prompts-and-stage-models) persists in
the same file as a YAML `model:` frontmatter key (`---\nmodel:
<providerID/modelID>\n---\n\n<content>`). Reads serve the content (the BODY —
frontmatter stripped) and the `model` (`null` when unset) SEPARATELY; the
raw-template boundary holds (no variable substitution on the read paths).
Delivery strips the frontmatter — the agent receives the content only. The
spawn-time model-pin chain resolves the stage model as its TOP tier (unset
falls through: assigned agent → default assigned → global Default model →
server default).

| | |
| --- | --- |
| `GET /api/prompts` | **prompts:read** — every stage's resolved prompt in flow order (all six always resolve: the stock fallback can never be missing). → `{prompts: [{stage, content, source, model}, ...]}` (`source`: `project` / `default`; `model`: the stage's selected model, `null` when unset) |
| `GET /api/prompts/{stage}` | **prompts:read** — the stage's resolved prompt (the project file when present and non-blank, else the embedded stock). → `{prompt: {stage, content, source, model}}`. 422 unknown stage. |
| `PUT /api/prompts/{stage}` | **prompts:write** — write the stage's project prompt file (creating the directory + file as needed); body `{content, model?}` — `content` is the file's body (required, non-blank); `model` is the `providerID/modelID` pin (the registry's ONE pin rule — 422 on a malformed shape), written to the file's frontmatter; `null`/absent unsets it (clears the frontmatter). The next trigger resolves the new content. → `{prompt}` (source `project`). 422 unknown stage, `project_dir` unset, or a malformed model. |
| `POST /api/prompts/{stage}/restore-default` | **prompts:write** — copy the embedded stock content INTO the project file (the file remains: visible and diffable in git; the source badge reads `project`). CONTENT-ONLY: the stage's model selection (the file's frontmatter `model:` key) is PRESERVED. → `{prompt}`. 422 unknown stage or `project_dir` unset. |

### 3.5 Todos

The full todo (list) is `{db_id, id, status, description, assigned_agent,
artifact_id, ticket_reference, lineage_todo_id}` — `description` is the
todo's OWN content (the builder-generated task text or a blocker note
recorded mid-flight; `null` when the todo carries none; an edit never forks
the artifact version).

| | |
| --- | --- |
| `GET /api/todos` | **todos:read** — every todo with its owning ticket context. → `{todos: [...]}` |
| `POST /api/tickets/{reference}/todos` | **todos:write** — agent-API-only (agent-driven: the UI has no "add todo" control — agents populate todos, matching the flow): creates a todo on the ticket. Ensures the ticket's artifact exists (find-or-create — no orphan), mints the never-reused `todo-{n}` id, and applies the optional content in the mint transaction. Body `{description?, assigned_agent?, status? ("future" \| "in-progress"; default `future`)}`. **NOT idempotent** — every call mints a NEW todo. → **201** `{todo}` (the full resource); logs `todo_created` on the ticket. 404 unknown ticket; 409 Done; 422 inactive ticket / unsupported status. |
| `PATCH /api/todos/{todo_id}` | **todos:write** — dual (board control + agent writes): the description edit — the flow's "blockers … updated on the todo item" path. The UI control lives on the in-progress todo's popup ("Edit description…", fix-board-control-gaps); its scope is intentionally narrower than the endpoint's — record-only/future/complete rows stay display-only in the UI. The artifact versions are NEVER touched (a blocker note must not fork the artifact version). Body `{description (required, non-empty)}`. → `{todo}` (compact); logs `todo_description_updated` on the owning ticket. **422 unknown todo** (this path's refusal — distinct from the 404 the action endpoints carry). Record-only todos (findings) ACCEPT the edit via the agent path: Review/Test record findings and blockers on todo items, and findings are record-only. |
| `PATCH /api/todos/{todo_id}/status` | **todos:write** — agent-API-only: the status lifecycle (artifacts-and-todos R2/R3 — executing agents drive it). Body `{status (required: "future" \| "in-progress" \| "complete" \| "paused" \| "record-only")}`. → `{todo}` (compact); logs `todo_status_changed` on the OWNING ticket. 422 unknown status / record-only todo / dependency-blocked todo; 409 Done ticket; 404 unknown todo. |
| `POST /api/todos/{todo_id}/pause` | **todos:write** — the popup pause (board-ui R6): in-progress → `paused`. → `{todo}`; logs `paused`. 422 other statuses / record-only; 409 Done ticket. (Dependency gating does NOT apply — halting work is never execution-relevant.) |
| `POST /api/todos/{todo_id}/resume` | **todos:write** — the popup resume: paused → `in-progress`. → `{todo}`; logs `resumed`. 422 other statuses / dependency-blocked (until the prerequisite completes); 409 Done ticket. |
| `POST /api/todos/{todo_id}/message` | **todos:write** — the popup send-message (board-ui R6): a typed prompt delivered to the agent executing the todo's ticket. Body `{message (required)}`. → `{todo}`; logs `message_injected` + best-effort live delivery (§2.5). 422 record-only; 409 Done ticket. |

### 3.6 Agent runs

| | |
| --- | --- |
| `POST /api/agent-runs/{id}/heartbeat` | **runs:write** — agent-API-only (agent-integration R6): records a heartbeat on the run (counter bump + UTC stamp; heartbeats are run state, NOT events). `{id}` is the run's database integer. → `{run}` (`{db_id, ticket_reference, role, session_name, status, heartbeat_count, signoff_iterations}`). A STALLED run that heartbeats again has answered the nudge — it resumes (Active) and the recovery is logged as resolved. 422 paused/completed runs; 404 unknown/non-numeric id. The supervisor sweep marks runs silent beyond `HEARTBEAT_TIMEOUT_SECONDS` as stalled (the F9 stall badge derives from this). |

### 3.7 Settings

The settings surface (add-settings-page; file tier from
add-file-driven-config D4): one state, two doors — the settings page and
agents read/write through these SAME endpoints (no human-only path). Every
item resolves **kanbyte.env file entry → built-in default** (the db-override
layer and the settings env tier retired), read per use from the process-wide
config cache (D3 — read once, write-through on every save), so a saved value
takes effect on the next use without a restart; a HAND-EDITED file reaches the
running app only through the flush-cache endpoint below (no file watcher).

| | |
| --- | --- |
| `GET /api/settings` | **settings:read** — every registry item resolved. → `{settings: [{key, group, group_description, label, description, type, validation, value, source, env_default, takes_effect, secret}, …]}` — `value` is the effective value (typed: booleans as booleans, seconds as numbers, the rest strings; `null` when unset), `source` is `file` / `env` / `default` (`env` survives for the secret alone — D5: env-only, valueless; no settings key resolves there any more), `env_default` is the built-in default, `description` is the item's concise "what this does" line (every key carries one — restructure-settings-rows), `group_description` the group's pane helper text (`null` when the group carries none — redesign-settings-page). Secret items carry `secret: true` and NO value (D5). |
| `PUT /api/settings/{key}` | **settings:write** — writes the kanbyte.env entry (atomic tmp+rename + cache refresh — write-through). Body `{value}` (a string; the registry's per-key rules are the value contract: `theme` light\|dark, booleans true\|false, seconds positive integers, URLs http(s), the model a non-empty `providerID/modelID`, `project_dir` a non-empty ABSOLUTE path). Logs `config_changed` (§4). 404 unknown/secret key; 422 invalid value (the reason names the key's rules). → `{setting: {…same shape as the listing…}}`. |
| `DELETE /api/settings/{key}` | **settings:write** — removes the kanbyte.env entry; the resolution falls back to the built-in default (or unset). Logs `config_changed`. 404 unknown/secret key. → `{setting: {…}}`. |
| `POST /api/settings/flush-cache` | **settings:write** — re-reads kanbyte.env into the process cache (add-file-driven-config D3/D8): the manual refresh for hand-edited files (the cache is read-once; there is no file watcher). → `{reloaded: bool, warnings: [string]}` — NEVER a hard failure (a missing file reports `reloaded: false` + a warning; corrupt lines warn and skip). No audit (a cache refresh is not a settings change). |
| `GET /api/models` | **settings:read** — the model discovery proxy (add-file-driven-config D8): the OpenCode server's model listing + default, queried server-side (the password stays env-only; the browser never calls OpenCode directly). Optional `?directory=…&api_url=…` (the first-start wizard passes the ENTERED values — not yet saved; the Settings picker omits them and reads the resolved settings). → `{models: [{providerID, modelID, name}, …], default: {…}\|null, location: {…}\|null, warning: string\|null}` — the graceful ladder: unreachable/empty ⇒ empty list + default-if-readable + a warning, never an error; an EMPTY listing for the entered dir warns (a typo'd/stale directory — nonexistent dirs answer empty). No caching (a live query per request). |

The registry (`src/domain/settings.rs`, 12 keys): `theme`, `live_spawn`,
`opencode_model`, `opencode_api_url`, `herdr_bin`,
`heartbeat_timeout_seconds`, `stall_timeout_seconds`, `high_thinking`,
`kanbyte_api_base`, `agent.default_assigned`, `project_dir`, plus the env-only
secret `opencode_password` (listed valueless; PUT/DELETE ⇒ 404 — secrets are
never configurable through settings, D5). `project_dir`
(add-file-driven-config D7) is the project docroot — a non-empty ABSOLUTE
path; the connection header injected into spawned agents names it as the
production docroot ("Your project root is {project_dir}…"; unset ⇒ the line
ships without + a warning). Deployment-level values (bind address, ports, app
URL/key, database paths) are excluded and stay env-owned (DEPLOYMENT.md).
`agent.default_assigned` (the Agents group, add-agent-registry) is a CHOICE
key: a registry agent name or unset — validated against the ENABLED pool on
save (a non-pool name ⇒ 422); it is the second tier of the Go-time model-pin
chain (§3.2). The rest of the `agent.*` namespace stays reserved.

### 3.8 Agent registry + assignment (add-agent-registry)

The registry is kanbyte's OWN server-side agent inventory (design decision
13): its own SQLite table, its own events, its own portability story (a fresh
DB starts empty). kanbyte NEVER calls the OpenCode server's agent endpoints —
the registry's `model` pin travels the already-wired `POST /api/session` body
path (§3.2), and the icon is kanbyte-rendered. One state, two doors: the
settings Agents group and agents read/write through these SAME endpoints
(decision 9).

| | |
| --- | --- |
| `GET /api/agents` | **agents:read** — every registry entry, name order (DISABLED entries included — the settings group renders them; the board's Assign dropdown filters to the enabled pool client-side). → `{agents: [{name, role, model, icon, enabled}, …]}` — `model` is the optional `providerID/modelID` pin, `icon` the optional glyph key or image URL, `enabled` the pool membership. |
| `POST /api/agents` | **agents:write** — registers a new entry. Body `{name (required, ≤64, no whitespace), role (required), model?, icon?, enabled? (default true — a new agent joins the pool)}`. → **201** `{agent}`; logs `agent_registry_changed` (ticketless; `{action: "created", name, fields}` — the full field set). 422 duplicate name / invalid field shape. |
| `PATCH /api/agents/{name}` | **agents:write** — merge-update (the framework's `Sometimes` three states): a field the request leaves out keeps its stored value, an explicit null/blank clears it, a value replaces it. Body: every field optional (`role`, `model`, `icon`, `enabled`). → `{agent}`; logs `agent_registry_changed` (`{action: "updated", name, fields}` — the CHANGED fields only). 404 unknown name (NO event); 422 invalid value. |
| `DELETE /api/agents/{name}` | **agents:write** — removes the entry (hard delete — the registry is configuration, not ticket state). → `{agent}` (the removed entry's fields); logs `agent_registry_changed` (`{action: "removed", name, fields}` — the full field set, the only record). 404 unknown name (NO event). An assignment naming a removed agent degrades to the documented fallback (no FK — D3). |

**The Go-time model-pin chain** (add-agent-registry D3; `src/application/live_spawn.rs`):
at Go time the live spawn resolves the owning session's model pin in order —
**the ticket's assigned agent's pin → `agent.default_assigned`'s pin → the
global `opencode_model` setting → the server default**. The front two tiers
are fail-soft (a broken pin warns and falls through); the global tier and its
error behavior are unchanged. The chain runs on BOTH the spawn and the
archive path (the owning session's pin resolves identically either way).

### 3.9 Tokens

See §2.3: `GET /api/tokens` (list, value-free), `POST /api/tokens` (issue —
value shown once), `DELETE /api/tokens/{id}` (revoke, idempotent). All
**tokens:admin**.

### 3.10 Events, board, history

| | |
| --- | --- |
| `GET /api/events/stream` | **tickets:read** — the SSE live stream (design decision 4): replays every logged event (or, with a `Last-Event-ID` resume header, every event after the client's last frame), then tails the log — one `update`-named SSE frame per event-log row, id = the global sequence number. Long-lived connection. |
| `GET /api/tickets/{reference}/history` | **tickets:read** — the ticket's event timeline + its database reference at the bottom (history-and-event-log R2 — what the History dropdown renders). → `{history: {ticket, database_id, events}}`. 404 unknown; Done tickets stay fully queryable. |
| `GET /api/board` | **tickets:read** — the stage-grouped board with the optional exact tag filter (`?tag=...`; board-ui R1). → `{board: [{stage, tickets}, ...]}` — one entry per stage in board order (empty columns included); inactive tickets never appear. |
| `GET /api/version` | (outside the auth group) — the framework demo route: `{laravel: <version>}`. |

## 4. Event categories

Every event-log row travels on the wire as
`{seq, kind, stage, actor, detail, occurred_at}` (the canonical shape shared
by the SSE stream and the History timeline). Stored `kind` strings
(`src/infra/sqlite/mapping.rs`):

| Stored kind | Captures |
| --- | --- |
| `ticket_created` | a ticket born (the opening Brief's creation — the single-ticket lifecycle mints no other tickets) |
| `human_green_light` | the human green-light gate event |
| `stage_triggered` | every stage trigger — the `stage` column carries the stage (brief/spec/tasks/review/test/done) |
| `artifact_version_appended` | an artifact version append (immutable, append-only) |
| `todo_status_changed` | a todo status transition (logged on the owning ticket) |
| `todo_created` | a todo minted on the ticket's artifact (add-todo-creation — the detail carries the new todo id) |
| `todo_description_updated` | a todo description edit — a blocker or refinement recorded on the todo item; distinct from `todo_status_changed` so History separates an edit from a status move |
| `paused` / `resumed` | todo pause / resume (distinct events) |
| `message_injected` | an injected message (review prompt, todo message) |
| `sub_agent_spawned` / `sub_agent_archived` / `sub_agent_renamed` | sub-agent lifecycle (distinct events) |
| `reviewer_signoff_iteration` | a reviewer sign-off iteration |
| `ticket_soft_deleted` / `ticket_restored` | soft delete / restore (ticket-lifecycle R4) |
| `owning_session_archived` | the ticket's LIFETIME owning agent's OpenCode session soft-archived at the Done close (the ticket's terminal archival effect; the sub-agent archival keeps using `sub_agent_archived`) |
| `stall_detected` / `stall_recovery_attempted` | stall detection / recovery attempt (nudge/retry/regenerate) |
| `thinking_fallback_recorded` | the reviewer's high-thinking fallback (agent-integration R2) |
| `stage_action_refused` | a refused stage action (green-light gate; auto-advance precondition) — an audit of an ATTEMPT; no state change |
| `agent_spawn_failed` | a failed Go-triggered live agent spawn (add-live-agent-spawn L7) — an audit of an ATTEMPT; the ticket transition stands |
| `config_changed` | a settings entry set/cleared (add-settings-page D9; file tier from add-file-driven-config D4) — ticketless (system-scoped, like `agent_registry_changed`); the detail carries `{key, old_value, new_value, old_source, new_source}` (sources `file`/`default`; `env` for the secret alone) and the request's actor channel |
| `agent_registry_changed` | an agent registry create/update/remove (add-agent-registry D2) — ticketless (the registry is configuration, like `config_changed`); the detail carries `{action, name, fields}` (the changed fields only on update; the full set on create/remove) and the request's actor channel |
| `agent_assigned` | a ticket's assigned agent set/cleared (add-agent-registry D3; logged on the ticket's History) — the detail carries `{agent, previous}` (nulls when unset/unassigned); idempotent (an unchanged assignment logs no second event) |
| `session_recovered` | a session recovery action (add-session-recovery; logged on the ticket's History) — the detail carries `{action, run_id, session_id?, model?}` (`action`: `reconnected` — the run's still-available session re-bound (its herdr tab restored) — or `restarted` — a fresh session re-paired as a new run record; `session_id` when the run's session is known; `model` when chosen/resolved on restart); one per recovery action (reconnect idempotent — no duplicate) |

Actors on events: `human-UI` / `Overseer-Agent` / `KanByte agent` / `auto`
(§1.3). The event log is append-only — never edited or deleted.

## 5. Drive the pipeline as an Overseer Agent

The full walkthrough (the happy path Brief → Done, then the branches). All
calls carry the seed token (or any token with the listed scopes); the
Overseer channel is recorded on every event.

```sh
API="http://127.0.0.1:8080/api"
# N2: the seed token comes from the environment / gitignored config only —
# never a committed value. See §2.4.
TOKEN="${KANBYTE_SEED_TOKEN:?set KANBYTE_SEED_TOKEN (env/gitignored config only)}"
AUTH="Authorization: Bearer ${TOKEN}"
JSON="Content-Type: application/json"
```

**1. Create the opening Brief** (tickets:write) → `KB-1`:

```sh
curl -s -X POST "$API/tickets" -H "$AUTH" -H "$JSON" \
  -d '{"title":"refresh-token auth","description":"the auth flow needs refresh tokens","tags":["auth"]}'
```

**2. Green-light it** (tickets:write — the human gate; idempotent) → status
`green-lit`:

```sh
curl -s -X POST "$API/tickets/KB-1/green-light" -H "$AUTH"
```

**3. Create Spec** (pipeline:trigger — gated: without step 2 this is 422 +
a `stage_action_refused` event) → `KB-1` advances to the Spec stage IN PLACE
(status `pending`; no successor ticket, no close):

```sh
curl -s -X POST "$API/tickets/KB-1/create-spec" -H "$AUTH"
```

**4. Create Tasks** (pipeline:trigger) → `KB-1` advances to the Tasks stage
IN PLACE (status `pending`):

```sh
curl -s -X POST "$API/tickets/KB-1/create-tasks" -H "$AUTH"
```

**5. Go — start execution** (pipeline:trigger) → `KB-1` in-progress:

```sh
curl -s -X POST "$API/tickets/KB-1/go" -H "$AUTH"
```

**6. Drive the todos** (todos:read/todos:write — the executing agents' work;
the Overseer supervises or drives it): populate the ticket's todos
(agent-driven — the UI has no "add todo" control), then list and transition
each todo:

```sh
# task out the spec — each call mints a NEW todo (creation is not
# idempotent; description/assigned_agent/status are optional):
curl -s -X POST "$API/tickets/KB-1/todos" -H "$AUTH" -H "$JSON" -d '{"description":"Implement the ingest endpoint"}'
curl -s "$API/todos" -H "$AUTH"
curl -s -X PATCH "$API/todos/todo-1/status" -H "$AUTH" -H "$JSON" -d '{"status":"in-progress"}'
curl -s -X PATCH "$API/todos/todo-1/status" -H "$AUTH" -H "$JSON" -d '{"status":"complete"}'
# record a blocker / refinement on a todo item (the todo's own content —
# the artifact versions stay untouched; record-only todos accept it too):
curl -s -X PATCH "$API/todos/todo-1" -H "$AUTH" -H "$JSON" -d '{"description":"BLOCKED: the upstream schema is missing"}'
# mid-flight steering: pause / resume / send a message to the executing agent
curl -s -X POST "$API/todos/todo-1/pause" -H "$AUTH"
curl -s -X POST "$API/todos/todo-1/resume" -H "$AUTH"
curl -s -X POST "$API/todos/todo-1/message" -H "$AUTH" -H "$JSON" -d '{"message":"keep the migrations reversible"}'
# or prompt the agent executing the TICKET itself (the board-ui R3 Update
# control's endpoint — the event detail distinguishes it from a review request):
curl -s -X POST "$API/tickets/KB-1/update-prompt" -H "$AUTH" -H "$JSON" -d '{"message":"wrap the migration in a transaction"}'
```

**7. Report execution complete** (pipeline:trigger — the auto-advance
driver): refused 422 while any actionable todo is incomplete; on success the
ticket advances IN PLACE to the Review stage with actor `auto`:

```sh
curl -s -X POST "$API/tickets/KB-1/execution-complete" -H "$AUTH"
```

**8. Review outcome** (pipeline:trigger — agent-API-only): `advance` ⇒ the
ticket advances IN PLACE to the Test stage:

```sh
curl -s -X POST "$API/tickets/KB-1/review-outcome" -H "$AUTH" -H "$JSON" \
  -d '{"outcome":"advance"}'
```

**9. Test outcome** (pipeline:trigger): `advance` ⇒ the ticket lands the
**Done stage — born terminal** (no further action is ever accepted on it):

```sh
curl -s -X POST "$API/tickets/KB-1/test-outcome" -H "$AUTH" -H "$JSON" \
  -d '{"outcome":"advance"}'
```

**The Done card**: no controls; its `db_id` (from
`GET /api/tickets/KB-1`) is the database reference for history lookup.
`GET /api/tickets/KB-1/history` stays fully queryable.

### 5.1 The rework branch

A review/test failure steps the SAME ticket back to the Tasks stage carrying
the findings (record-only todos recorded on the ticket at the failed stage):

```sh
# findings = the record-only finding todo ids (GET /api/todos)
curl -s -X POST "$API/tickets/KB-1/review-outcome" -H "$AUTH" -H "$JSON" \
  -d '{"outcome":"rework","summary":"the spec gaps found in review","findings":["todo-7"]}'
```

→ the ticket steps back to Tasks IN PLACE (the Tasks artifact gains a version
seeded with the summary; every finding todo gains a lineage-linked todo; the
`stage_triggered` (tasks) event records the deciding actor). A stepped-back
ticket re-runs the FULL forward path — a test failure does not skip Review
(Tasks → Review → Test → Done on the one reference).

### 5.2 Restart from learnings

The Brief action on any non-Done card RESETS the same ticket to the Brief
stage (status `pending`), preserving its full history and appending a fresh
Brief artifact version seeded with the learnings:

```sh
curl -s -X POST "$API/tickets/KB-1/brief-restart" -H "$AUTH" -H "$JSON" \
  -d '{"learnings":"the auth flow needs refresh tokens"}'
```

### 5.3 Heartbeats (executing agents)

An executing agent keeps its run alive (the sweep marks silent runs stalled —
the F9 stall badge):

```sh
curl -s -X POST "$API/agent-runs/1/heartbeat" -H "$AUTH"
```

A STALLED run that heartbeats again has answered the nudge — it resumes and
the recovery is logged as resolved.

### 5.4 Scoped tokens instead of the seed

The seed token is the bootstrap credential; properly scoped tokens are the
steady state (§2.3):

```sh
# issue (value shown ONCE — store it now)
curl -s -X POST "$API/tokens" -H "$AUTH" -H "$JSON" \
  -d '{"name":"overseer-1","scopes":["tickets:read","tickets:write","pipeline:trigger","todos:read","todos:write","prompts:read","actor:overseer-agent"]}'

# use it
AUTH="Authorization: Bearer <the-issued-value>"

# revoke (idempotent; revoked ⇒ 401 from then on)
curl -s -X DELETE "$API/tokens/1" -H "$AUTH"
```

## 6. Parity and the contract harness

The API path is proven equivalent to the UI path by the dual-path contract
harness (`tests/contract/parity.rs` + the three pilots in `tests/contract.rs`):
identical resulting state + identical event-log shape, **ONLY the actor
field differing** (api-parity R2). Todo creation + the description edit
(agent-driven — no UI control) carry their own dual-path leg in
`tests/api_todo_creation.rs`. The normalization rules (refs/todo-ids →
placeholders; event kind + stage + normalized detail compared; actor checked
per side) are the contract G4's Playwright leg reimplements against the same
endpoints — pinned in
[`parity-matrix.md` § Contract harness](parity-matrix.md#contract-harness-the-dual-path-comparison).

## 7. Change checklist (api-parity R3)

Every change that adds or alters an endpoint updates, in the SAME change:

1. this document (endpoint reference §3, scopes §2.2, events §4, walkthrough
   §5 as applicable),
2. [`parity-matrix.md`](parity-matrix.md) (forward row + reverse-coverage row
   + the route tally),
3. the scope vocabulary in `src/application/tokens.rs` if a new scope is
   introduced,
4. the E-gate coverage check stays green: `cargo test --test
   parity_matrix_coverage`.