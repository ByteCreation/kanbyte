# agent-integration Specification

## Purpose

Defines how KanByte agents and their sub-agent rosters run the ticket's stages: ownership and session naming, roster naming with thinking-level fallback, herdr tab lifecycle, project-committed stage prompt files, supervision, and run control.

## Requirements

### Requirement: Owning agent and session naming

Each stage ticket SHALL have an owning KanByte agent paired with the ticket through its history; the owning agent SHALL rename its session to the ticket reference plus a very short title.

#### Scenario: Session rename on acceptance

- **WHEN** a stage ticket is accepted by its owning agent
- **THEN** the session is renamed to "<REF> <very short title>"

### Requirement: Sub-agent roster with thinking fallback

The owning KanByte agent SHALL spawn a builder on default thinking and a reviewer on high thinking "if available", naming sub-agents "<REF> <ROLE-IN-CAPS> <name>", adding them to the herdr session just after itself, and iterating until the reviewer signs off. When high thinking is unavailable the reviewer SHALL fall back to the best available level and record the fallback as an event.

#### Scenario: Roster spawn and sign-off iteration

- **WHEN** a stage ticket begins execution
- **THEN** builder and reviewer sub-agents are spawned with the naming convention and each sign-off iteration is logged

#### Scenario: High thinking unavailable

- **WHEN** high thinking is not available for the reviewer
- **THEN** the reviewer runs at the best available level and the fallback is logged

### Requirement: Per-stage sub-agent roster

Sub-agent names SHALL follow: BRIEF-REVIEWER (brief); SPEC-WRITER and SPEC-REVIEWER (spec); TASK-BUILDER and TASK-REVIEWER (tasks); TASK-EXECUTOR and TASK-EXECUTOR-REVIEWER (execute tasks); REVIEWER-BUILDER and REVIEWER-REVIEWER (execute review); TEST-BUILDER and TEST-REVIEWER (execute test).

#### Scenario: Stage roster naming

- **WHEN** sub-agents are spawned for any stage ticket
- **THEN** their session names use the stage's roster names in the "<REF> <ROLE-IN-CAPS> <name>" convention

### Requirement: Previous-stage sub-agent archival

Starting a stage SHALL archive the previous stage's sub-agents and close their herdr tabs, logging each archival.

#### Scenario: Stage advance archival

- **WHEN** the next stage ticket is triggered
- **THEN** prior sub-agents are archived, their herdr tabs closed, and events logged

### Requirement: Versioned stage prompts

Stage prompts (seeded from the Flow diagram) SHALL be stored in the database and versioned; an edit appends a new version used by subsequent runs.

#### Scenario: Prompt edit

- **WHEN** a stage prompt is edited
- **THEN** a new version is appended and subsequent runs use it

### Requirement: Heartbeat and supervisor sweep

Agent runs SHALL write heartbeats while active; a scheduled sweep SHALL detect runs silent beyond a timeout, mark them stalled, and surface the stall on the card. Stage transitions SHALL be idempotent so a retried run never duplicates artifacts.

#### Scenario: Stalled run surfaced

- **WHEN** a run misses heartbeats beyond the timeout
- **THEN** the sweep marks it stalled and the card shows the stall state

### Requirement: Automatic stall recovery

On a stalled run the supervisor SHALL nudge the agent with a prompt, and if the run remains unresponsive SHALL retry or regenerate the AgentRun carrying the ticket history; every attempt SHALL be logged. Recovery SHALL NOT apply to gated stops.

#### Scenario: Nudge resumes a stalled run

- **WHEN** a run stalls and the nudge prompt receives a response
- **THEN** the run continues and the recovery event is logged

#### Scenario: Regeneration after failed nudge

- **WHEN** a nudged run remains unresponsive
- **THEN** a new AgentRun is regenerated carrying the ticket history, without duplicating artifacts

#### Scenario: Idempotent retry

- **WHEN** a stalled run is retried
- **THEN** no duplicate artifacts or tickets are created

### Requirement: Pause/resume and message injection

The system SHALL pause a run on pause, resume on unpause, and inject typed messages into the executing agent's session, logging both as events.

#### Scenario: Message injected

- **WHEN** a message is sent from the todo popup
- **THEN** the agent receives it and an event is logged

### Requirement: Agent registry

KanByte SHALL maintain a server-side registry of named agent configurations — unique name, role label, optional model pin, optional icon, enabled flag — persisted on the portable SQLite volume. The registry SHALL be readable/writable through parity endpoints (`GET`/`POST /api/agents`, `PATCH`/`DELETE /api/agents/{name}`) behind new scopes `agents:read` / `agents:write`, every mutation appending an `agent_registry_changed` audit event (`{action, name, fields}`).

#### Scenario: Configuring an agent

- **WHEN** a user POSTs a new agent `{name, role, model, icon}` through the parity endpoint
- **THEN** the agent exists in the registry, an `agent_registry_changed` event is logged with the request's actor, and the agent appears in the settings Agents group

#### Scenario: Deleting an unknown agent

- **WHEN** a caller DELETEs a name absent from the registry
- **THEN** the request is refused with 404 and no event is logged

### Requirement: Available agents and endpoint configuration

The registry SHALL be the available-agents pool. OpenCode endpoint configuration SHALL remain the single `opencode_api_url` setting (with `kanbyte_api_base` for the agents' callback); per-agent endpoints SHALL NOT exist — one kanbyte node talks to one OpenCode server.

#### Scenario: Endpoint configuration stays global

- **WHEN** a user looks for a per-agent endpoint setting
- **THEN** none exists; the endpoint is the global `opencode_api_url` setting, and the registry carries only the agent's model pin

### Requirement: Ticket agent assignment

A ticket SHALL carry an optional assigned agent (a registry name), settable through `POST /api/tickets/{ref}/assign-agent` (tickets:write; empty unassigns; 404 unknown; 409 Done), appending an `agent_assigned` event (`{agent, previous}`). At Go time the owning session's model pin SHALL resolve: assigned agent's pin → `agent.default_assigned`'s pin → global `opencode_model` → server default.

#### Scenario: Assigning an agent to a ticket

- **WHEN** a user assigns a configured agent to a non-Done ticket
- **THEN** the ticket carries the assignment, an `agent_assigned` event is logged, and a later Go spawns the owning session on the assigned agent's model pin

#### Scenario: Unassigned ticket falls back

- **WHEN** Go starts a ticket with no assigned agent
- **THEN** the pin resolves through `agent.default_assigned` then the global `opencode_model`, exactly as before this change

### Requirement: Avatar resolution closes gap G4

Todo-row and card-level avatars SHALL resolve the agent icon from the registry by `assigned_agent` name; unknown or missing names SHALL keep the documented initials/placeholder fallback. The card-level avatar SHALL render the ticket's assigned agent (it is no longer a permanent neutral placeholder).

#### Scenario: Assigned agent shows its icon

- **WHEN** a ticket is assigned to a registry agent with an icon
- **THEN** the card avatar renders that agent's icon, and todo rows naming that agent render it too

#### Scenario: Unknown name keeps the fallback

- **WHEN** a todo's `assigned_agent` names no registry agent
- **THEN** the row renders the documented initials fallback and nothing breaks

### Requirement: The connection header carries the project docroot

The live-spawn connection header SHALL carry the resolved `project_dir` as the agents' production docroot — the "anything the agents do outputs in that directory" semantics. The OpenCode API IGNORES directory scoping, so the injection rides the documented steering mechanism (the connection header / ticket content), NEVER the API. Unset project_dir: the header ships without the line and warns (the spawn is not blocked — the gate and the min-config onboarding own readiness).

#### Scenario: A spawned agent knows its docroot

- **WHEN** a roster spawns with `project_dir` configured
- **THEN** the connection header tells the agent the project root it works in — no workspace path rides the API, exactly as the steering discipline requires

#### Scenario: Unset docroot degrades with a warning

- **WHEN** a spawn runs before onboarding set project_dir
- **THEN** the header ships without the docroot line, a warning records the gap, and the spawn proceeds (the existing fail-soft contract)

### Requirement: D1 reconciliation — production docroot, test isolation unchanged

`project_dir` SHALL configure the PRODUCTION docroot — D1's "agent PRODUCTION work happens in the project repo", made explicit configuration. TEST-output isolation is UNCHANGED: e2e/live-test output still goes to the workspace base (`E2E_FF_WS_BASE` / `<project>/.kanbyte/workspaces/<REF>/work/`), steered by ticket content / runbook — the landed D1 requirements are not contradicted. This requirement resolves the deferred spawn-time workspace-injection TODO.

#### Scenario: Test output stays isolated in-project

- **WHEN** a TEST agent runs against an in-project kanbyte instance
- **THEN** its generated output lands in that project's `.kanbyte/workspaces/<REF>/work/` (the D1 convention) while a PRODUCTION agent works the configured project_dir docroot

#### Scenario: The steering mechanism is unchanged

- **WHEN** kanbyte spawns an agent
- **THEN** no directory path travels through the API — direction rides the connection header / ticket content / runbook, exactly as the landed D1 requirements pin

### Requirement: Ticket workspaces group a ticket's sessions

When KanByte spawns a herdr session for a ticket, the session's tab SHALL be created inside a herdr workspace labeled with the ticket's reference. The workspace SHALL be created on the ticket's first tab-opening spawn and reused for every later tab-opening spawn of that ticket, resolved by label so it survives KanByte restarts without KanByte-side state.

#### Scenario: First spawn creates the workspace

- **WHEN** a ticket's owning session is accepted (Go)
- **THEN** a workspace labeled with the ticket reference exists and the owning tab is created inside it

#### Scenario: Later spawns reuse the workspace

- **WHEN** the same ticket spawns roster sub-agents (or any later tab-opening spawn path)
- **THEN** their tabs are created inside the same ticket workspace, and no second workspace for that reference exists

#### Scenario: Herdr unavailable degrades as before

- **WHEN** herdr is missing or workspace creation fails
- **THEN** the tab opens in the default workspace (or the synthetic-handle behavior applies) with a warning, and the spawn is never failed

### Requirement: Ticket workspaces outlive ticket completion

KanByte SHALL close sub-agent tabs on stage advance and archival as specified, but SHALL NOT close a ticket's workspace — at Done or otherwise. Workspace closure is a manual herdr operation belonging to the user.

#### Scenario: Done ticket keeps its group

- **WHEN** a ticket reaches Done and its owning sessions are archived
- **THEN** its tabs may be closed, but its workspace remains in herdr as the ticket's group

### Requirement: Live stage-execution spawn

Starting a stage's execution via the Go trigger SHALL, when live spawn is enabled, spawn the stage's roster, open herdr tabs, archive the previous stage's sub-agents, and deliver the versioned prompt to the ticket's existing lifetime owning-agent session. Go SHALL NOT create or re-pair an owning agent. Spawn failures SHALL be audited fail-soft: the ticket transition stands and an `AgentSpawnFailed` event is logged on the ticket.

#### Scenario: Go spawns the roster and prompts the lifetime agent

- **WHEN** Go starts a Pending Tasks, Review, or Test ticket and live spawn is enabled with reachable adapters
- **THEN** the stage's roster runs exist, herdr tabs are opened for each sub-agent in roster order, the previous stage's sub-agents are archived, and the versioned prompt is delivered to the ticket's existing lifetime owning-agent session — the trigger creates and re-pairs no owning agent (a ticket whose history predates its lifetime agent gets the lifetime agent ensured here, never a fresh per-stage owning agent)

#### Scenario: Spawn is idempotent

- **WHEN** Go is pressed again on a ticket that already has agent runs
- **THEN** no additional sessions, runs, tabs, or events are created by the retry

#### Scenario: Spawn failure is fail-soft

- **WHEN** an adapter call fails during spawn
- **THEN** the ticket still transitions to in-progress with its trigger event, an `AgentSpawnFailed` event is logged on the ticket, and the Go request succeeds

#### Scenario: Disabled by default

- **WHEN** live spawn is not enabled
- **THEN** Go never attempts a spawn — no sessions, runs, tabs, or spawn events are created

### Requirement: Session naming format

Every OpenCode session SHALL be named `{ref} {ticket type} {session identifier}` — single spaces: the ticket's reference; the ticket type (the ticket's stage in title case: Brief, Spec, Tasks, Review, Test, Done); the session identifier (the session's role in caps). This supersedes the `<REF> <ROLE-IN-CAPS> <name>` sub-agent convention and the `<REF> <very short title>` owning convention.

#### Scenario: A roster session name

- **WHEN** a TASK-EXECUTOR spawns on the Tasks ticket K-7
- **THEN** its OpenCode session is named "K-7 Tasks TASK-EXECUTOR"

#### Scenario: The owning session name

- **WHEN** a chain's owning agent is accepted
- **THEN** its session is named "{root ref} Brief KANBYTE" and the name stays fixed across every stage of the chain

### Requirement: Roster identifier vocabulary and uniqueness

A roster session's identifier SHALL be its role's display name from the canonical eleven-role vocabulary. Within a ticket no two live sessions SHALL share a name: each role spawns once per stage (idempotency guards stand) and rework loops mint a new reference.

#### Scenario: No name collision within a ticket

- **WHEN** a ticket's stages spawn and a rework loop generates a new Tasks ticket
- **THEN** every live session name within the original ticket is unique, and the rework ticket's sessions carry the new reference

### Requirement: The herdr surface follows the session name

A session's herdr tab label SHALL be its session name; the herdr agent name SHALL sanitize from it per the existing constraint (lowercase shape, truncated to 32 characters, collision suffix), while the OpenCode title keeps the full name.

#### Scenario: A long role name

- **WHEN** a TASK-EXECUTOR-REVIEWER session names a tab
- **THEN** the tab label is the full session name and the herdr agent name is the sanitized truncation

### Requirement: Session availability detection

KanByte SHALL be able to check whether an OpenCode session is still available (exists and not archived) through the session driver's availability check, before any reconnect. The check SHALL be fail-soft (a failing endpoint reads as unavailable, never as an error that blocks recovery).

#### Scenario: An available session

- **WHEN** the owning run's session exists and is not archived
- **THEN** the availability check reports available, and reconnect is offered

#### Scenario: An archived or missing session

- **WHEN** the session is archived or the endpoint cannot be reached
- **THEN** the check reports unavailable, and restart is the recovery path

### Requirement: Reconnect a ticket's session

KanByte SHALL expose `POST /api/tickets/{ref}/reconnect-session` (tickets:write; optional `run_id`, defaulting to the owning run): when the run's session is available, its herdr tab SHALL be (re)opened in the ticket's workspace bound to that session and attached to the run — no new prompt, no new session. The action SHALL be idempotent, SHALL refuse Done and unavailable sessions with 409, and SHALL log a `session_recovered` event (`{action: "reconnected"}`).

#### Scenario: Reconnecting a session closed in herdr

- **WHEN** a user reconnects a ticket whose session is still available but whose herdr tab is closed
- **THEN** a tab bound to that session opens in the ticket's workspace, the run carries the tab handle, and a `session_recovered` event is logged

#### Scenario: Unavailable session refuses reconnect

- **WHEN** reconnect is requested for a run whose session is archived or missing
- **THEN** the request is refused with 409 (the UI offers restart) and no tab or event is produced

### Requirement: Restart a ticket's session with a fresh one

KanByte SHALL expose `POST /api/tickets/{ref}/restart-session` (tickets:write; optional `run_id` + `model`): a fresh OpenCode session on the chosen model (else the pin chain) SHALL be created, re-paired to the ticket as a new run record carrying the ticket history, and given its herdr tab in the ticket's workspace. The action SHALL refuse Done with 409, malformed models with 422, SHALL be fail-soft on herdr failure, and SHALL log a `session_recovered` event (`{action: "restarted"}`).

#### Scenario: Restarting after the session is gone

- **WHEN** a user restarts a ticket whose session is unavailable, choosing a model
- **THEN** a new session on that model spawns, the new run carries the ticket history, a tab opens in the ticket's workspace, and a `session_recovered` event is logged

### Requirement: Automatic stall recovery restores the herdr tab

A stall-recovered (regenerated) run SHALL have its herdr tab restored in the ticket's workspace through the same binding mechanism — fail-soft (a herdr failure never fails the regeneration) — so automatic recovery is as visible and recoverable as manual recovery. The existing stall events and ledger stand unchanged.

#### Scenario: A stalled run regenerates visibly

- **WHEN** the supervisor regenerates a stalled run
- **THEN** the regenerated run's tab opens in the ticket's workspace bound to its new session, and the regeneration succeeds even if the tab step fails

### Requirement: Lifetime ticket agent

When a brief ticket is created, KanByte SHALL spawn the chain's owning agent (OpenCode session + herdr tab in the brief ticket's workspace + owning run) — gated by the live-spawn setting, fail-soft, idempotent per chain. The owning run SHALL survive every stage transition and be archived only at chain close. This supersedes the per-Go owning session of the live-spawn change.

#### Scenario: Brief creation spawns the lifetime agent

- **WHEN** a brief ticket is created with live spawn enabled
- **THEN** the chain's owning agent exists in OpenCode and in a herdr tab in the brief ticket's workspace, and its run is recorded on the chain root

#### Scenario: Stage transitions preserve the agent

- **WHEN** the chain advances through spec/tasks/review/test triggers
- **THEN** the lifetime owning run and its tab survive, and no second owning run is minted for the chain

### Requirement: Stage triggers prompt the lifetime agent

Green light, create-spec, create-tasks, and Go triggers SHALL deliver the versioned stage prompt to the lifetime owning agent's session (the header carrying the lifetime run's id). Outcome endpoints stay agent-initiated.

#### Scenario: A stage trigger prompts the persistent agent

- **WHEN** a stage trigger fires on a chain with a lifetime agent
- **THEN** the stage prompt is delivered to the lifetime agent's session, not to a freshly created one

### Requirement: Every stage spawns its diagram roster in its group

Each stage trigger SHALL spawn the flow diagram's roster for that stage (brief → BRIEF-REVIEWER; spec → SPEC-WRITER/REVIEWER; tasks authoring → TASK-BUILDER/REVIEWER; execute → TASK-EXECUTOR pair; review → REVIEWER pair; test → TEST pair), each tab landing in the stage ticket's herdr workspace. Previous-stage rosters archive with their tabs closed at the next trigger, as specified.

#### Scenario: Spec trigger swaps rosters

- **WHEN** the create-spec trigger fires
- **THEN** BRIEF-REVIEWER's tab is closed and its session archived, and SPEC-WRITER/REVIEWER spawn as tabs in the spec ticket's workspace

### Requirement: Done closes every agent of the chain

When the Done ticket is born, chain close SHALL close every live agent of the chain: every stage roster (tab closed + session soft-archived — including the final stage's) AND the lifetime owning agent (tab closed + session archived). Fail-soft per item and idempotent. This supersedes the owning-tab survival reading.

#### Scenario: Done cleans the whole chain

- **WHEN** the test outcome advances to Done
- **THEN** the TEST-* roster and the lifetime agent have their tabs closed and sessions archived, and the Done transition's response stands regardless

### Requirement: Done removes the chain's workspaces

After the chain's agent tabs are closed, KanByte SHALL close the chain's herdr workspaces (label-resolved per the chain's ticket references). This SUPERSEDES the never-close-workspaces requirement at Done: workspaces stay open for every non-Done ticket; at chain end the empty groups are removed so the user is not overwhelmed.

#### Scenario: Workspaces vanish at chain end

- **WHEN** chain close has closed all the chain's tabs
- **THEN** the chain's workspaces are closed, and a non-Done ticket's workspace remains untouched

### Requirement: Roster spawns are idempotent per roster context

The spawn idempotency guard SHALL be keyed to the target roster, not merely to the ticket: a stage trigger is a no-op only when the rosters it would spawn already have runs on the ticket. A ticket carrying one roster's runs (the tasks-authoring pair from create-tasks) SHALL still spawn a different roster context (the execute TASK-EXECUTOR pair) on `go`, archiving the outgoing same-ticket roster as the incoming one lands.

#### Scenario: Go on an authored Tasks ticket spawns the execute roster

- **WHEN** `go` fires on a Tasks ticket that already has TASK-BUILDER/REVIEWER runs from create-tasks
- **THEN** the TASK-EXECUTOR/TASK-EXECUTOR-REVIEWER roster spawns (the guard does not skip on the authoring runs) and the authoring pair archives as the execute roster lands

#### Scenario: A retried go for the same roster is a no-op

- **WHEN** `go` fires twice on a ticket for the same roster context
- **THEN** the second `go` spawns nothing (the roster already has runs) — retry idempotency is preserved

### Requirement: Previous-stage archival includes the OpenCode session

When a stage start archives the previous stage's sub-agents, each sub-agent's OpenCode session SHALL ALSO be soft-archived through the documented OpenAPI (`PATCH /api/session/{id}` with `archived: true`) via `SessionDriver::archive_session`, alongside the herdr close. The existing `SubAgentArchived` event SHALL remain the audit of the act. Archival SHALL be idempotent (already-archived sessions skipped) and fail-soft (a failure SHALL NOT fail the committed stage start; it is warned, not raised).

#### Scenario: Stage advance archives sub-agent sessions

- **WHEN** a stage starts and the previous stage had live sub-agents with OpenCode sessions
- **THEN** each sub-agent's herdr tab closes AND its OpenCode session is soft-archived, with one `SubAgentArchived` event per sub-agent

#### Scenario: Archive failure does not fail the stage start

- **WHEN** the OpenCode archive of a sub-agent session fails (server unreachable, error response)
- **THEN** the stage start completes, a warning is logged, and the transition's events stand

#### Scenario: Retried stage start does not re-archive

- **WHEN** a stage start is retried after the sub-agents were already archived
- **THEN** already-archived sub-agents are skipped; no duplicate driver call or event

### Requirement: Chain close archives the owning agent sessions

When a ticket chain closes — the Done ticket is born terminal and its predecessor closes — the OpenCode sessions of EVERY owning agent run recorded for the chain's executed tickets SHALL be soft-archived through the documented OpenAPI. Each archival SHALL be logged as an `owning_session_archived` event on the History of the ticket whose owning session was archived. Archival SHALL be idempotent and fail-soft (a failure SHALL NOT fail the committed chain-close transition).

#### Scenario: Done closes the chain and archives its agents

- **WHEN** the Test outcome advances and the Done ticket is generated
- **THEN** each owning session recorded for the chain's executed tickets is soft-archived, and one `owning_session_archived` event is recorded per archived session on that ticket's History

#### Scenario: Chain close is not blocked by an archive failure

- **WHEN** one owning-session archive fails during chain close
- **THEN** the Done transition stands, the failure is warned, and the remaining sessions are still attempted

### Requirement: Session lifecycle operations use documented OpenAPI only

Agent-session lifecycle operations (create, rename, prompt, archive) SHALL go through the OpenCode server's documented OpenAPI endpoints; there SHALL be no CLI shortcuts for OpenCode session operations. KanByte SHALL NOT use hard-delete (`DELETE /api/session/{id}`) — it archives, never destroys. herdr tab operations (CLI) are tab/UI operations and outside this requirement.

#### Scenario: Archive via the documented endpoint

- **WHEN** kanbyte archives any agent session
- **THEN** the archive travels as `PATCH /api/session/{id}` with `archived: true` per the server's OpenAPI, and no hard delete is issued

### Requirement: Terminal archival is audited with one additive event kind

Terminal owning-session archival SHALL append the additive event kind `owning_session_archived` (mapped in both directions in the event mapping) carrying the session identity and ticket reference, with the transition's actor. Previous-stage sub-agent archival SHALL continue to use `SubAgentArchived` — no second kind for the same act. The event log remains append-only.

#### Scenario: The event shape

- **WHEN** an owning session is archived at the ticket's Done close
- **THEN** an `owning_session_archived` event is stored in the canonical wire shape `{seq, kind, stage, actor, detail, occurred_at}` on that ticket's History

### Requirement: Archival wiring adds no HTTP surface

The archival wiring SHALL NOT add routes, handlers, scopes, or UI controls — it is internal wiring of existing transitions. The parity matrix, the agent-facing API docs, and the dual-path contract surface SHALL be unchanged by this capability.

#### Scenario: Coverage checks stay green untouched

- **WHEN** this change lands
- **THEN** the parity-matrix coverage check passes with no new rows, and no new endpoint exists in the route surface
