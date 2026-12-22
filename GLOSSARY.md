# KanByte Glossary

Domain-driven design glossary. Updated in the same change that introduces or renames a domain term.
Source of truth for terminology: `openspec/diagrams/*.drawio` (XML over PNG) and `openspec/changes/add-kanbyte-foundation/`.

## Product & runtime

- **kanbyte**: the project/application: an agent-driven Kanban organizer, one Docker container per project.
- **KanByte agent**: the agent that owns delivery for a ticket; runs in OpenCode; paired with the ticket through its history; renames its session to the ticket reference plus a very short title.
- **Overseer Agent**: the API-side actor that triggers stage actions through the API (the machine overseer); actor channel `Overseer-Agent`.
- **Human**: the single user of the Web UI; actor channel `human-UI`.
- **auto**: actor channel for system-triggered (ungated auto-advance) actions.
- **Web UI**: the Inertia React board, served by nginx in front of the Laravel Rust binary.
- **Board**: the card view grouped by current stage ticket type, with tag filtering.
- **herdr**: the external tool hosting KanByte agent sessions and tabs; in-scope dependency isolated behind the swappable `Herdr` trait; sub-agent tabs are closed on stage advance.
- **OpenCode**: the agent runtime and ticket entry point; KanByte agents run in it.
- **SQLite (WAL)**: the database; one per container volume.
- **nginx**: front listener per container: serves static Inertia assets, reverse-proxies dynamic requests, proxies SSE with buffering off.
- **supervisord**: keeps nginx and the Rust binary in one container.
- **SSE**: server-sent events; the live-update channel for the UI.

## Ticket & chain

- **Ticket**: the unit of work; each pipeline stage is itself a ticket in a chain.
- **unique reference** (`<REF>`): the stable, human-readable ticket identifier field; used in session names, cards and DB lookups.
- **Stage**: one of Brief, Spec, Tasks, Review, Test, Done.
- **Brief / Spec / Tasks / Review / Test / Done ticket**: the stage tickets.
- **Chain**: the sequence of stage tickets; generating a successor ticket closes the predecessor.
- **Green light**: the explicit human gate event on a Brief ticket; the only human gate before spec generation.
- **Gate**: the explicit stops of the pipeline: the human green-light gate and the terminal Done state. Gated actions never auto-continue and are never auto-recovered.
- **Auto-advance**: ungated completed stages automatically trigger the next stage action (logged with actor `auto`) until a gate or completion.
- **Rework cycle**: built-in flow (not a gate): a review failure or a test failure spawns a new Tasks ticket carrying finding lineage; a test failure skips Review.
- **Tags**: agent-generated labels on a ticket, shown on the card meta line.
- **Reference / dependencies element**: the card element listing a ticket's references and dependencies.
- **Soft delete / inactive**: deletion sets status `inactive` only after a UI confirmation; never hard-deleted; an agent can restore.
- **Done ticket**: terminal ticket; the card shows no controls and displays the database id for history lookup.

## Artifacts, todos, dependencies

- **Artifact**: the versioned, immutable-per-version output of a stage (brief, spec, task list, review, test plan, done summary); regeneration appends a version.
- **Todo**: an item within an artifact (task, review item, test); carries a globally unique, never-reused id preserved across all history.
- **Todo statuses**: `future` (greyed), `in-progress` (actionable), `complete` (ticked), `paused` (pause icon; press again to resume), `record-only` (display-only, greyed — review findings).
- **Finding**: a review gap or failed-test issue carried by rework tickets (todo-to-finding lineage).
- **Rework lineage**: the todo→finding link on rework tickets (artifacts-and-todos R7): every new todo on a rework Tasks ticket carries the id of the record-only finding todo (review gap / failed test) that caused the rework. Lineage is a plain pointer column (`lineage_todo_id`, migration 2026_12_20_120011) — not a dependency edge, so it carries no gating semantics and a record-only finding never deadlocks the rework todo.
- **Dependency**: a first-class edge: todo→todo within a ticket (e.g. task 1 before task 2, todo 2 before todo 3) and todo/test→ticket; dependencies gate execution order.

## Agents & runs

- **AgentRun**: one execution attempt of a stage ticket; heartbeats while active; carries status and error.
- **Roster**: per-stage sub-agent names: BRIEF-REVIEWER; SPEC-WRITER, SPEC-REVIEWER; TASK-BUILDER, TASK-REVIEWER; TASK-EXECUTOR, TASK-EXECUTOR-REVIEWER; REVIEWER-BUILDER, REVIEWER-REVIEWER; TEST-BUILDER, TEST-REVIEWER.
- **Naming convention**: sub-agents are named `<REF> <ROLE-IN-CAPS> <name>` and added to the herdr session just after the owning KanByte agent.
- **Thinking levels**: builders run on default thinking; reviewers on high thinking "if available"; when unavailable the reviewer falls back to the best available level and records the fallback.
- **Session driver**: the domain port the app drives OpenCode sessions through — create, rename, prompt, archive, and spawn sub-agent sessions, with opaque string session ids. Unlike the sync herdr port it is async (driving a remote session is network I/O), so adapters are substituted generically, not as trait objects; the real adapter is reqwest-based, tests use fakes.
- **Sign-off**: reviewer sub-agent approval of stage output; each iteration is logged; stages iterate until sign-off.
- **Heartbeat**: liveness signal an AgentRun writes via the API while active.
- **Stall**: a run silent beyond the timeout; detected by the supervisor sweep; surfaced on the card.
- **Stall recovery**: automatic: nudge with a prompt → retry or regenerate the AgentRun carrying ticket history → log every attempt; gated stops are exempt.
- **Nudge**: the first recovery step on a stalled run: the supervisor sends a recovery prompt to the run's OpenCode session (targeted by its persisted session id); a run that remains unresponsive is regenerated on a later pass. Failed nudge attempts are logged and still consume the first step (the next pass escalates).
- **Supervisor sweep**: the minute-granularity scheduled pass (`kanbyte:sweep`, every minute, UTC) that marks every active run silent beyond the heartbeat timeout as stalled and emits one stall-detected event per run (surfaced on the card's history), then takes one recovery step per stalled run. Paused runs are excluded — a paused run is not silent-by-failure.
- **No backfill**: the sweep's evaluation rule (reviewer C5d): evaluation happens only against the injected current time — missed sweep minutes during downtime are never processed retroactively; a silent run is marked exactly once, at the first sweep after the timeout elapses.
- **Stage prompt**: the per-stage agent prompt, stored in the DB, versioned; edits append a version.

## UI controls & history

- **Create Spec / Create Tasks**: buttons on Brief/Spec cards that trigger stage generation (prompt to the owning KanByte agent).
- **Go**: button on Tasks/Review/Test cards that starts/continues execution of the current stage.
- **Update**: button that sends a prompt to the agent executing the ticket.
- **Brief (action)**: button that restarts the chain from a fresh Brief ticket seeded with everything learned; existing tickets preserved.
- **Red X / delete**: soft delete with a confirmation popup.
- **Review link**: card element opening a central prompt to the owning KanByte agent to review/edit the ticket.
- **Todo pause/message popup**: edit control on in-progress todos: pause (icon swaps to pause; press again to resume) or send-message (typed prompt to the executing agent).
- **History dropdown**: card element rendering the event timeline with the ticket's database reference at the bottom.
- **Event / event log**: append-only record of everything (creation, green light, triggers with actor, artifact and prompt version appends, todo status changes, pause/resume, messages, sub-agent lifecycle, sign-off iterations, closes, rework creation, stall detection and recovery attempts); actors: `human-UI`, `Overseer-Agent`, `KanByte agent`, `auto`.
- **Unique todo id**: globally unique, never-reused identifier on every todo/test, preserved across versions and history.

## Engineering

- **Parity matrix**: published mapping of UI control → endpoint → pre-state → state delta → events emitted.
- **Agent token**: scoped credential for agent API access (api-parity R4); never seeded or committed with real values — configured from env/gitignored config (reviewer N2).
- **Dual-path contract test**: action performed via UI path (Playwright) and API path (cargo), asserting identical state + event shape with only the actor differing.
- **Trait-first design**: domain traits written first with trait tests, then business logic; framework and external tools isolated behind traits.
- **Module layers**: domain (traits) → application (services) → api → ui; infrastructure adapters (sqlite, opencode, herdr, sse) implement domain traits only — the dependency direction never inverts (design decision 13).
- **Glossary discipline**: this file is updated in the same change that introduces or renames a term.
- **Host portability**: the app runs in any Docker-capable environment; all host-specific values (ports, OpenCode endpoint, herdr path, timeouts, volume paths) come from env/config; no hardcoded workstation paths.

## Application services (Phase D)

- **Event hub**: the application `EventLogService` — the single emission path for every captured event: every state mutation records exactly one event through it, with its actor channel. The domain `EventLog` trait has no DB-backed impl (sync trait vs async repositories); the hub is the DB-backed path.
- **Ticketless event**: an event that belongs to no single ticket (stage prompt version appends are system-scoped audits); stored with the empty ticket-reference sentinel, it never appears in any ticket's History timeline.
- **Dependency resolver**: the application service that gates execution order: todo→todo edges within one ticket and todo/test→ticket edges; a todo is blocked until every prerequisite completes. Resolution is the domain trait's fail-closed rule over a live status snapshot — unknown statuses count as unsatisfied.
- **Stage prompt seed**: the version-1 stage prompts extracted from the pinned `Flow.drawio` (lane N's KanByte Agent cell seeds stage N, HTML-stripped); seeding is idempotent, and prompt edits happen through the versioned store, never by editing the diagram.
- **Pipeline engine**: the application service (task 4.2) orchestrating the ticket chain: stage triggers generate successor tickets and close predecessors, the green-light gate refuses spec generation without a human green light, rework outcomes create lineage-linked Tasks tickets, ungated completions auto-advance with actor `auto` until the next gate or terminal state, Done is terminal, and restart via Brief seeds a fresh chain — every entry point takes an actor channel so the UI and Overseer API paths are identical apart from the channel.
- **Stage-action refusal**: the audit event (`StageActionRefused`, additive beyond history-and-event-log R1) logged when the engine refuses a stage action: spec generation attempted without the green light (pipeline-orchestration R2), or an auto-advance attempt whose completion precondition is not met. A refusal never changes state; gated stops are never auto-recovered.
- **Agent integration service**: the application service (task 4.5; agent-integration R1–R4): owning-agent acceptance (session rename to `<REF> <very short title>`, owning AgentRun minted as the pairing record, herdr tab opened), roster spawn with the thinking policy and recorded fallback, per-stage roster naming, reviewer sign-off iteration logging, and previous-stage archival on stage advance (sub-agent herdr sessions archived and tabs closed; the owning agent's tab survives) — every event through the hub with its actor channel. R6–R8 (heartbeat/sweep/stall-recovery/pause-resume/injection) live in the agent supervision service below.
- **Agent supervision service**: the application service (task 4.5; agent-integration R6–R8; D-part-3b): the heartbeat writer (counter bump + UTC stamp, no per-heartbeat event; a stalled run that heartbeats again has responded — it resumes and the recovery is logged as resolved), the supervisor sweep (silent active runs → stalled + stall-detected events, paused excluded, no backfill, `now` injected for testability), automatic stall recovery (nudge → regenerate carrying the ticket history; never on gated stops; every attempt logged — the attempt ledger is reconstructed from the append-only event log via the machine-readable `run #<id>` detail prefix), pause/resume (paused excluded from the sweep; resume re-stamps liveness for a fresh silence window), and message injection (send_prompt to the run's OpenCode session + message-injected event) — every event through the hub with its actor channel.

## Scoped-token auth (Phase E-1a)

- **Scoped token**: a named, revocable API credential (`agent_tokens` table) carrying resource scopes (`tickets:read`, `tickets:write`, `pipeline:trigger`, `todos:read`, `todos:write`, `tokens:admin`; the wildcard `*` grants all) plus an optional reserved channel declaration. The value is minted with the OS CSPRNG, shown exactly once at issuance, never re-surfaced by the list endpoint, and never committed with real values (reviewer N2). Revocation stamps `revoked_at` (soft; revoked tokens authenticate as invalid); the seeded config token is not a row and is revoked by clearing its env var.
- **Actor channel**: the attribution every event carries (api-parity R2): `human-UI` (no bearer token — the single user, no login; gap G5), `Overseer-Agent`, `KanByte agent`, or `auto`. A scoped token's channel comes from its reserved declaration (`actor:overseer-agent` / `actor:kanbyte-agent`; no declaration ⇒ KanByte agent default); the seed token authenticates as Overseer-Agent.
- **Parity endpoint**: one API endpoint serving both the Web UI path (no token ⇒ HumanUi) and the agent API path (scoped token ⇒ its channel) — same route, same handler, same service; the recorded actor is the ONLY difference (api-parity R2/R4). There is no privileged human-only path.
- **Seed token**: the bootstrap credential (`KANBYTE_SEED_TOKEN`, env/gitignored config only — N2) that authenticates with the wildcard scope as the Overseer-Agent channel before any scoped token exists; unset ⇒ not a credential.
- **Require-scope check**: the per-route middleware rule (403 on insufficient scope); the HumanUi channel carries every scope (there is no login to scope), tokens carry only their declared scopes.

## Remaining API surface (Phase E-1b)

- **Stage outcome**: the Review/Test decision recorded through the API (pipeline-orchestration R3): `advance` generates the next stage ticket (Test for Review, the terminal Done for Test) and closes the stage ticket; `rework` generates a rework Tasks ticket whose artifact is seeded with the summary and whose todos carry the finding lineage (`findings` = the record-only finding todo ids). The deciding actor's channel is recorded on every event of the transition; Done tickets refuse (409), wrong stages refuse (422).
- **Execution-complete report**: the auto-advance driver endpoint (pipeline-orchestration R4): reports the Tasks-stage execution complete; refused (422 + `StageActionRefused` event) while any actionable todo is incomplete or the ticket has no artifact; on success the Review ticket generates with actor `auto`.
- **Blocked todo**: a todo with at least one prerequisite unsatisfied in the live status snapshot (the dependency resolver's fail-closed rule). Dependency gating (artifacts-and-todos R5) is enforced at the todo transition point — before every `update_status` and `resume` — refusing with 422 carrying the blocking prerequisite detail; `pause` is exempt (halting work is never execution-relevant), so a todo blocked mid-flight can still pause but not resume until its prerequisite completes.
- **Scope expansion (E-1b)**: the scoped-token vocabulary grows to eight resource scopes — `prompts:read` (stage-prompt reads) and `runs:write` (the agent heartbeat endpoint) are additive; semantic precision over a smaller vocabulary, and the HumanUi channel still carries every scope.
- **Event stream**: the SSE endpoint (`GET /api/events/stream`, tickets:read — the History timeline resource as push): one `update`-named frame per event-log row (id = the global sequence number, the resume anchor; data = the row's JSON), `Last-Event-ID` resume replays every event after the cursor before live-tailing with a 1s poll of the event repository (single-user app; SQLite has no pub/sub). The framework supplies the response shape (`text/event-stream`, `x-accel-buffering: no`, keep-alive); Phase F wires nginx buffering off.
- **Best-effort message delivery**: the E-1b delivery glue above the event-recording layer: after the review-prompt and todo send-message endpoints record their `MessageInjected` event (the parity source of truth — unchanged shape), the message is ALSO delivered to the ticket's owning KanByte agent when there is one to deliver to — an Active owning run (role-less) carrying its OpenCode session id. Fail-soft by contract: no owning run, no session, run not active, or OpenCode unreachable NEVER fails the request; the event log remains the record and a failed attempt is logged at warn level.

## Dual-path contract & coverage (Phase E-2)

- **Contract harness**: the reusable API-path comparison scaffolding (`tests/contract/parity.rs`, module `parity`): reference/todo-id normalization (`KB-{n}` → `<REF>`, `todo-{n}` → `<TODO>`, replacement descending), event-frame projection (kind + stage + normalized detail — the actor excluded from the frame), ticket/todo state snapshots, and the dual-path assertion (identical frame sequences, side A recording exactly `human-UI` and side B exactly its agent channel — ONLY the actor differing). The cargo reference implementation of the dual-path contract test; G4's Playwright leg reimplements the same rules against the same parity endpoints.
- **Contract pilot**: one of the two api-parity R2 mandated scenarios driven through the harness via BOTH channels — the stage trigger (create-spec) and the todo pause (then resume) (`tests/contract.rs`).
- **Coverage check**: the E-gate test (`tests/parity_matrix_coverage.rs`): every route in `src/routes/api.rs` appears in the parity matrix (forward + reverse-coverage sections), the matrix carries no phantom endpoints, every board-ui control family (R1–R7 + F9) is mapped, every endpoint maps to its trigger, and the documented route tally matches the parsed route surface.
- **Flagged control gap**: a board-ui control without a parity endpoint, documented in the parity matrix rather than hidden (E2-FLAG-1: the board-ui R3 **Update** control — send a prompt to the agent executing the ticket; the nearest existing channels are the review-prompt and todo message endpoints) pending adjudication.

## Adjudicated follow-up (E2-FLAG-1 resolved)

- **Update prompt**: the dedicated parity endpoint for the board-ui R3 Update control — `POST /api/tickets/{reference}/update-prompt` (tickets:write): a prompt to the agent executing the ticket (Tasks/Review/Test cards), recorded as a `MessageInjected` event with the update-specific detail ("update prompt to the executing agent: …") and delivered best-effort to the owning agent (fail-soft, same contract as the review-prompt channel). Adjudicated as a DEDICATED endpoint rather than a review-prompt reuse: the R4 channel logs a review/edit-request detail, which would be misleading for an update instruction. This resolves E2-FLAG-1 (recorded above as pending); the resolution is documented in the parity matrix, the guards in `tests/api_update_prompt.rs`, and the third contract pilot in `tests/contract.rs` (the two api-parity R2 pilots above plus this one).

## Web UI display layer (Phase F-1)

- **Board page**: the Inertia `Board` page rendered at `GET /` (the scaffold Welcome page retired — the board IS the application's view): six stage columns (Brief, Spec, Tasks, Review, Test, Done — `overall.drawio` order, empty columns included) + the agent-generated tag filter. Assembled by the web handler through the SAME application services the API parity endpoints use (one board assembly — the shared `board_columns`; thin client, decision 9).
- **Card anatomy**: the board-ui R2 element set on every ticket card — 2-line truncated agent-generated title; tag meta line; reference/dependencies element; Review link (F-2 slot); truncated stage summary (the ticket description); History dropdown; artifact rows with assigned-agent icons; assigned avatar; marked control slots.
- **Control slot**: a clearly marked empty region in the card component (`data-slot="card-header-controls" / "review-link" / "card-footer-controls"`, each `data-filled-by="F-2"`) that Phase F-2 fills with the interactive control — F-1 renders the slots empty and wires no card mutations. Done cards render NO footer slot at all (board-ui R7 display half).
- **Tag filter (mechanism)**: the board's tag filter is a QUERY PARAM (`/?tag=…`) applied server-side through the same `TicketService::board(tag)` exact-tag filter `GET /api/board?tag=` uses; the chips list the FULL unfiltered vocabulary, and the filter survives the SSE reload (the URL is the filter state).
- **Event stream hook (`useEventStream`)**: the client hook subscribing to `GET /api/events/stream` (the E-1b wire format: `update`-named frames, id = the global seq): network errors ride EventSource's native reconnect (which sends `Last-Event-ID` — the resume anchor); the `</stream>` end frame (server shutdown) triggers a manual backoff reconnect (1s → 15s cap, reset on delivery). The consumer turns frames into a debounced `router.reload()` — the server stays the source of truth (no client-side board assembly).
- **New Brief affordance**: the board's minimal ticket-creation control (ticket-lifecycle R1: the Web UI SHALL create the opening Brief) — title + description posted through the parity endpoint `POST /api/tickets` (no bearer token ⇒ HumanUi ⇒ tickets:write; the API group is CSRF-exempt). Tags stay agent-generated (R3); F-2 may extend the form.
- **Assigned avatar (gap G4 fallback)**: the data model carries no avatar/agent-identity read surface, so the card's assigned avatar renders a neutral placeholder glyph and todo-row agent icons derive deterministically from the `assigned_agent` name (initials circle). Gap G4 provides the real avatar source.

## Board controls — interactive half (Phase F-2)

- **Stage controls (filled control slots)**: the board-ui R3/R5 controls that fill the card's marked control slots — Green Light (pending Brief cards; disappears once green-lit, after which Create Spec appears), Create Spec (green-lit Brief cards), Create Tasks (non-closed Spec cards), Go (pending/in-progress Tasks/Review/Test cards — start/continue), Update (typed prompt to the executing agent, `POST /api/tickets/{ref}/update-prompt`), and the Brief action (restart from learnings, `POST /api/tickets/{ref}/brief-restart`). Each control renders from the payload's stage/status (display state) and calls its parity endpoint (decision 9); the API enforces the guards.
- **Red X delete with confirmation**: the board-ui R3 delete control — a confirmation popup gates `DELETE /api/tickets/{ref}` (soft delete); dismissing the popup (Cancel/outside click/Escape) makes NO call and emits NO event. Shown on every non-terminal card; Done cards render none.
- **Review link channel (implemented)**: the board-ui R4 control — under the summary, on EVERY card (documented reading: R7's no-controls rule scopes to footer/header card controls; the Review link is anatomy). Opens the review-prompt channel (`POST /api/tickets/{ref}/review-prompt`): a central prompt to the owning KanByte agent, logged as a `message_injected` event. On a Done card the API refuses (409) — surfaced through the toast channel.
- **Todo popup**: the board-ui R6 edit control on an in-progress todo — the row's pencil icon opens a popup offering pause or send-message; the paused row's pause icon IS the resume control ("pressing it again SHALL resume"). Icon swaps come from the server's status after reload, never a local toggle. Record-only rows stay greyed and are NOT actioned (artifacts-and-todos R3).
- **Stall badge**: the F9 derived display state on a card whose agent run the supervisor sweep has marked stalled (agent-integration R6) — an amber "Run stalled" pill. Data source: the additive board-page prop `stalledTickets` (read through the application supervisor service — NOT a new endpoint); SSE `stall_detected`/recovery events ride the debounced board reload. Heartbeat recovery clears the badge on the next reload.
- **Action toast (error surface)**: the board's ONE error channel — every control failure (409 Done / 422 guard / 401-403 auth / network) surfaces the API's message verbatim through the toast stack (`lib/boardActions` → `ActionToasts`); dialogs stay open on failure so the user can correct and retry. Consistent across all controls (the F-1 New Brief inline error migrated to it).
- **Prompt dialog**: the shared typed-prompt popup behind the Update, Brief-action, and Review controls (one component, three body fields: `message` / `learnings` / `message`) — trigger button + textarea + parity-endpoint call; success closes it and reloads the board.

## Done-checklist review (Phase G-3, 2026-12-20)

- **Rework cycle — correction (supersedes the "a test failure skips Review" reading of the entry above)**: the built behaviour (and the pinned Flow): a test failure spawns the rework Tasks ticket directly (the Test ticket closes); the rework ticket's todos then execute and auto-advance to a NEW Review ticket like any Tasks ticket — Review recurs after rework (`rework_cycles_recur_and_the_chain_stays_cycle_safe` asserts "Review recurs after rework"; the README pipeline diagram shows both rework branches flowing back into Review). What the test-failure transition skips is the Test→Done path, not the Review stage: rework work is reviewed again before it can reach Test.

## Live agent spawn (add-live-agent-spawn)

- **Live spawn**: the Go trigger's production agent spawn, gated by `KANBYTE_LIVE_SPAWN` (off by default — a spawned agent is real LLM work on this node, so the cost stays explicit). After the Go transition commits, it archives the previous stage's sub-agents, creates the ticket's owning OpenCode session, accepts the ticket (owning AgentRun + herdr tab), spawns the stage's roster, and delivers the stage prompt. Idempotent on existing runs; fail-soft by contract — any adapter failure is audited as an `agent_spawn_failed` event + warned, and never fails the Go request.
- **Connection header**: the prefix the live spawn puts in front of the stage prompt delivered to the owning session — it names the ticket and the KanByte API base (`KANBYTE_API_BASE`), carries the `Authorization: Bearer` seed token (`KANBYTE_SEED_TOKEN`, env-only per N2) when set, and gives the heartbeat guidance for the minted runs (owning AgentRun id + its `POST /api/agent-runs/{id}/heartbeat` endpoint + the roster run ids — without them the runs go silent past the heartbeat timeout and the sweep falsely marks them stalled, agent-integration R6); without a token the agent cannot authenticate and the omission is warned at spawn time.

## Todo creation (add-todo-creation)

- **Todo description**: the todo's own content — a nullable `todos.description` column (migration `2026_12_21_120000`): the builder-generated task text the Tasks stage populates, or the blocker note recorded mid-flight ("blockers … updated on the todo item"). It is NOT an artifact version: a description edit never forks the artifact version. Optional at creation; editable through `PATCH /api/todos/{todo_id}`; rendered under the todo id on the card row.
- **Todo creation**: `POST /api/tickets/{reference}/todos` (todos:write) — ensures the ticket's artifact exists (find-or-create; `todos.artifact_id` is NOT NULL), mints the never-reused `todo-{n}` id, and applies the caller's optional `{description?, assigned_agent?, status?}` (default `future`; creation takes `future`/`in-progress` only — the lifecycle's other statuses are transitions) in the mint transaction. AGENT-DRIVEN: the UI has no "add todo" control — agents populate todos, matching the flow. Not idempotent (every call mints a NEW todo).
- **TodoCreated**: the event logged on the OWNING ticket when a todo is minted — the detail carries the new todo id. Beyond history-and-event-log R1, additive.
- **TodoDescriptionUpdated**: the event logged when a todo's description is edited — the flow's blocker/refinement path, recorded without forking the artifact version. Distinct from `TodoStatusChanged` so History separates an edit from a status move. Record-only todos (findings) ACCEPT the edit — Review/Test record findings and blockers on todo items, and findings are record-only. An unknown todo refuses with 422 (no event).

## Settings (add-settings-page)

- **Settings page**: the `/settings` web page (reached from a board-header affordance) listing every configurable item grouped, each with its effective value, source, validation rules, and take-effect semantics; secret-backed items are listed valueless with an "edit via environment" note. The same registry serves the parity API (`GET/PUT/DELETE /api/settings`) — one state, two doors.
- **Settings override**: a db row (`settings` table, `key` primary key, migration `2026_12_21_130000`) holding the current value of one configurable key plus its write stamp (`updated_by`/`updated_at`). Current-state ONLY — the change history lives in the append-only `config_changed` events, never in the table. Env values never land here; secrets never do either.
- **Effective value / source**: the resolution order every consumer applies per use — db override → env value → built-in default. The `source` labels which tier supplied the value (`db` / `env` / `default`); a value with no override and no env tier is unset (the theme follows the OS; the model pin falls to the OpenCode server's default). Because resolution is per use, every override takes effect on the next use WITHOUT a restart.
- **Reserved Agents namespace**: the `agent.*` key namespace is RESERVED for gap G4 (the agent-identity model → avatar/assignment defaults) and ships with NO items in this change; `SettingKey::parse` refuses `agent.*` (404 at the API). G4's change registers its items and group on the same registry with no structural change.
- **ConfigChanged**: the ticketless (system-scoped, like `StagePromptVersionAppended`) audit event logged on every set/clear of a settings override, carrying `{key, old_value, new_value, old_source, new_source}` with the request's actor channel. Beyond history-and-event-log R1, additive: configuration history is settings-scoped, not ticket history.
- **Theme (server-backed)**: the `theme` settings key (`light` | `dark`; unset = follow the OS `prefers-color-scheme`). The blocking head script reads the SERVER-RENDERED value (db override → OS preference → light) before first paint — FOUC-safe; the board's toggle writes through `PUT /api/settings/theme` (optimistic, revert + surfaced error on failure). `localStorage['kanbyte-theme']` is no longer read or written; a previously stored choice falls back to the OS preference until re-toggled (single-user dev tool — documented, not migrated).

## Agent lifecycle archive (add-agent-lifecycle-archive)

- **Previous-stage archival (OpenCode side)**: stage advance archives the previous stage's sub-agents on BOTH sides — alongside the herdr close and `sub_agents.archived_at` stamp, each sub-agent's OpenCode session is soft-archived through the documented OpenAPI (`PATCH /api/session/{id}` with `archived: true`, via `SessionDriver::archive_session`; never a hard delete). Idempotent (already-archived sub-agents are skipped — no duplicate driver call or event) and fail-soft (a driver failure is warned and never fails the committed stage start); the existing `SubAgentArchived` event remains the audit of the act.
- **Terminal archival / owning-session archival**: the lifecycle's archive half at chain close — when the Done ticket is born terminal (`record_test_outcome` Advance, the only Done-generation site), EVERY owning agent run's OpenCode session recorded for the chain's executed tickets is soft-archived (each stage's Go mints its OWN owning session, and stage advance deliberately preserves predecessor owning agents). Each archival logs one `owning_session_archived` event on THAT ticket's History (actor = the transition's actor). Idempotent via the local record (an archived run is stamped `Completed` — a retried chain close never re-archives), fail-soft per session (a failure is warned, the remaining sessions are still attempted, the Done transition stands, no failure event). KanByte archives, never destroys: `DELETE /api/session/{id}` is never used; herdr tab operations (CLI) are tab/UI operations, outside this lifecycle.

## Tab-attached agent binding (herdr open_tab fix)

- **Tab-attached agent binding**: a KanByte herdr tab is never a bare shell — `open_tab(session_name, session_id)` gives the tab's pane a process bound to the tab's OpenCode session. The real adapter creates the tab (`herdr tab create --label <name> --no-focus`), resolves the new pane (the create reply's `.result.root_pane.pane_id`, else a `pane list` lookup by tab id), then starts the session's agent in it: `herdr agent start <sanitized-name> --kind opencode --pane <pane_id> -- --session <session_id>` (the opencode TUI attaches to the existing session via `--session`, so clicking the tab shows THAT session, not a blank instance). The agent name is the session name sanitized to herdr's `[a-z][a-z0-9_-]{0,31}` shape (lowercase; out-of-shape characters → `-`; runs collapsed; leading `-` dropped; truncated to 32; leading non-letter → `a`; empty → `agent`), with a deterministic FNV-1a-of-session-id suffix (retry once) on a name collision among live agents. Fallback ladder: name-collision retry → `herdr pane run <pane_id> opencode --session <session_id>` → warn and leave the label-only tab; `agent_not_ready` (the agent started but is blocked) stops the ladder — the pane is occupied, typing into it would double-start opencode. Fail-soft throughout (design L7): every failure warns; Go never fails because of herdr. The owning agent's tab binds the owning session; each roster sub-agent's tab binds its OWN sub-agent session.
