# Spec Delta

## MODIFIED Requirements

### Requirement: Previous-stage sub-agent archival

Starting a stage SHALL archive the previous stage's sub-agents and close their herdr tabs, logging each archival.

#### Scenario: Stage advance archival

- **WHEN** the next stage of the ticket is triggered
- **THEN** prior sub-agents are archived, their herdr tabs closed, and events logged

### Requirement: Roster spawns are idempotent per roster context

The spawn idempotency guard SHALL be keyed to the target roster AND to liveness: a stage trigger is a no-op only when the rosters it would spawn already have a live (non-archived) run on the ticket. Archived runs never block a respawn — so a ticket carrying one roster's live runs still spawns a different roster context on `go`, and a ticket that steps back to a stage it previously ran (rework) respawns that stage's roster instead of no-oping.

#### Scenario: Go on an authored Tasks ticket spawns the execute roster

- **WHEN** `go` fires on a Tasks ticket that already has live TASK-BUILDER/REVIEWER runs from create-tasks
- **THEN** the TASK-EXECUTOR/TASK-EXECUTOR-REVIEWER roster spawns (the guard does not skip on the authoring runs) and the authoring pair archives as the execute roster lands

#### Scenario: A retried go for the same roster is a no-op

- **WHEN** `go` fires twice on a ticket for the same roster context while that roster still has a live run
- **THEN** the second `go` spawns nothing (the roster already has a live run) — retry idempotency is preserved

#### Scenario: Rework respawns a stepped-back stage's roster

- **WHEN** a ticket steps back to Tasks (its earlier execute-roster runs now archived) and `go` fires
- **THEN** the Tasks execute roster respawns despite the archived runs, because the guard is liveness-aware and the outgoing roster archived first

### Requirement: Ticket workspaces group a ticket's sessions

When KanByte spawns a herdr session for a ticket, the session's tab SHALL be created inside the ticket's ONE herdr workspace, labeled with the ticket's reference. That single workspace is created on the ticket's first tab-opening spawn and reused for every later spawn across every stage — the lifetime agent and each stage's roster all land in it — resolved by label so it survives KanByte restarts without KanByte-side state.

#### Scenario: First spawn creates the workspace

- **WHEN** a ticket's lifetime agent is spawned and accepted (its first tab-opening spawn)
- **THEN** the ticket's workspace exists and the lifetime tab is created inside it

#### Scenario: Later spawns reuse the workspace

- **WHEN** the same ticket advances stages and spawns each stage's roster (or any later tab-opening spawn path)
- **THEN** their tabs are created inside the same ticket workspace, and no second workspace for that reference exists

#### Scenario: Herdr unavailable degrades as before

- **WHEN** herdr is missing or workspace creation fails
- **THEN** the tab opens in the default workspace (or the synthetic-handle behavior applies) with a warning, and the spawn is never failed

### Requirement: Owning agent and session naming

Each ticket SHALL have one owning KanByte agent — its lifetime agent — paired with the ticket through its history; the owning agent SHALL name its session from the ticket's single reference as `{ref} KANBYTE`, fixed across every stage of the ticket's life (no separate short-title element).

#### Scenario: Session rename on acceptance

- **WHEN** a ticket is accepted by its owning (lifetime) agent
- **THEN** the session is named "<REF> KANBYTE" — the ticket reference plus the KANBYTE role, with no separate short title

### Requirement: Session naming format

Every OpenCode session SHALL be named from the ticket's single reference: the lifetime agent `{ref} KANBYTE`, and a stage agent `{ref} {stage} {ROLE}` — single spaces, the stage in title case (Brief, Spec, Tasks, Review, Test, Done), the role in caps. Because the ticket never changes reference, every session across the lifecycle carries the same `<REF>`.

#### Scenario: A roster session name

- **WHEN** a TASK-EXECUTOR spawns on ticket KB-1 at its Tasks stage
- **THEN** its OpenCode session is named "KB-1 Tasks TASK-EXECUTOR"

#### Scenario: The owning session name

- **WHEN** the ticket's lifetime agent is accepted
- **THEN** its session is named "KB-1 KANBYTE" and the name stays fixed across every stage

### Requirement: Roster identifier vocabulary and uniqueness

A roster session's identifier SHALL be its role's display name from the canonical vocabulary. Within a ticket no two live sessions SHALL share a name: each role spawns once per stage (idempotency guards stand), and a rework that steps the ticket back to Tasks archives the outgoing roster before the new one lands, so no live collision occurs on the one reference.

#### Scenario: No name collision within a ticket

- **WHEN** a ticket's stages spawn and a rework steps it back to Tasks
- **THEN** every live session name within the ticket is unique, with the archived roster's name free for the rework roster to reuse on the same reference

### Requirement: Lifetime ticket agent

When a ticket is created, KanByte SHALL spawn its lifetime agent (OpenCode session + herdr tab in the ticket's workspace + owning run) — gated by the live-spawn setting, fail-soft, idempotent per ticket. The lifetime run SHALL survive every stage transition and be archived only at Done.

#### Scenario: Brief creation spawns the lifetime agent

- **WHEN** a ticket is created with live spawn enabled
- **THEN** the ticket's lifetime agent exists in OpenCode and in a herdr tab in the ticket's workspace, and its run is recorded on the ticket

#### Scenario: Stage transitions preserve the agent

- **WHEN** the ticket advances through spec/tasks/review/test stages
- **THEN** the lifetime run and its tab survive, and no second lifetime run is minted for the ticket

### Requirement: Stage triggers prompt the lifetime agent

Green light, create-spec, create-tasks, and Go triggers SHALL deliver the versioned stage prompt to the ticket's lifetime agent's session (the header carrying the lifetime run's id). Outcome endpoints stay agent-initiated.

#### Scenario: A stage trigger prompts the persistent agent

- **WHEN** a stage trigger fires on a ticket with a lifetime agent
- **THEN** the stage prompt is delivered to the lifetime agent's session, not to a freshly created one

### Requirement: Every stage spawns its diagram roster in its group

Each stage trigger SHALL spawn the flow diagram's roster for that stage (brief → BRIEF-REVIEWER; spec → SPEC-WRITER/REVIEWER; tasks authoring → TASK-BUILDER/REVIEWER; execute → TASK-EXECUTOR pair; review → REVIEWER pair; test → TEST pair), each tab landing in the ticket's single herdr workspace. Previous-stage rosters archive with their tabs closed at the next trigger, as specified.

#### Scenario: Spec trigger swaps rosters

- **WHEN** the create-spec trigger fires on the ticket
- **THEN** BRIEF-REVIEWER's tab is closed and its session archived, and SPEC-WRITER/REVIEWER spawn as tabs in the ticket's workspace

### Requirement: Sub-agent roster with thinking fallback

The owning KanByte agent SHALL spawn a builder on default thinking and a reviewer on high thinking "if available", naming sub-agents "{ref} {stage} {ROLE}" per "Session naming format", adding them to the ticket's herdr workspace just after itself, and iterating until the reviewer signs off. When high thinking is unavailable the reviewer SHALL fall back to the best available level and record the fallback as an event.

#### Scenario: Roster spawn and sign-off iteration

- **WHEN** a ticket begins execution at a stage
- **THEN** builder and reviewer sub-agents are spawned with the "{ref} {stage} {ROLE}" naming convention and each sign-off iteration is logged

#### Scenario: High thinking unavailable

- **WHEN** high thinking is not available for the reviewer
- **THEN** the reviewer runs at the best available level and the fallback is logged

### Requirement: Per-stage sub-agent roster

Sub-agent names SHALL follow: BRIEF-REVIEWER (brief); SPEC-WRITER and SPEC-REVIEWER (spec); TASK-BUILDER and TASK-REVIEWER (tasks); TASK-EXECUTOR and TASK-EXECUTOR-REVIEWER (execute tasks); REVIEWER-BUILDER and REVIEWER-REVIEWER (execute review); TEST-BUILDER and TEST-REVIEWER (execute test).

#### Scenario: Stage roster naming

- **WHEN** sub-agents are spawned for any stage of the ticket
- **THEN** their session names use the stage's roster names in the "{ref} {stage} {ROLE}" convention per "Session naming format"

## REMOVED Requirements

### Requirement: Ticket workspaces outlive ticket completion

**Reason**: Contradicted the chain-close behavior (which closed workspaces at Done) and is retired by the single-ticket model's one-workspace-per-ticket lifecycle: the ticket's workspace now closes at Done.

**Migration**: The workspace closes at Done (see "Done removes the ticket's workspace"); sub-agent tabs still close on stage advance/archival as before.

### Requirement: Done closes every agent of the chain

**Reason**: Chain-model requirement — the single-ticket model has no chain; Done is the final stage of the one ticket.

**Migration**: Replaced by "Done closes every agent of the ticket".

### Requirement: Done removes the chain's workspaces

**Reason**: Chain-model requirement that closed the chain's multiple per-stage-ticket workspaces; the single-ticket model has one workspace per ticket.

**Migration**: Replaced by "Done removes the ticket's workspace".

### Requirement: Chain close archives the owning agent sessions

**Reason**: Chain-model requirement that archived owning sessions across the chain's executed tickets; the single-ticket model has one ticket with one lifetime run.

**Migration**: Replaced by "Done archives the ticket's owning session".

## ADDED Requirements

### Requirement: Stage work routes to its designated specialist

Each stage's specialist work SHALL be passed to its designated specialist agent, briefed with what it needs to do: spec authoring to SPEC-WRITER, execution to the executor/builder agent. The lifetime agent owns and coordinates the ticket — and authors the opening Brief, which BRIEF-REVIEWER reviews — but specialist stage work goes to the roster specialists, and the author/reviewer split holds at every stage whose roster defines both.

#### Scenario: Spec work goes to the spec writer

- **WHEN** the create-spec trigger fires on the ticket
- **THEN** the spec authoring work is briefed to and performed by SPEC-WRITER, not the lifetime agent

#### Scenario: Execution work goes to the builder

- **WHEN** the Go trigger starts a ticket's Tasks execution
- **THEN** the execution work is passed to the executor/builder agent, not the lifetime agent

### Requirement: Done closes every agent of the ticket

When the ticket reaches the Done stage, the close SHALL close every live agent of the ticket: every stage roster (tab closed + session soft-archived — including the final stage's) AND the lifetime agent (tab closed + session archived). Fail-soft per item and idempotent.

#### Scenario: Done cleans the whole ticket

- **WHEN** the test outcome advances the ticket to Done
- **THEN** the TEST-* roster and the lifetime agent have their tabs closed and sessions archived, and the Done transition's response stands regardless

### Requirement: Done removes the ticket's workspace

After the ticket's agent tabs are closed, KanByte SHALL close the ticket's single herdr workspace (label-resolved by its reference). Workspaces stay open for every non-Done ticket; at Done the empty group is removed so the user is not overwhelmed.

#### Scenario: Workspace vanishes at Done

- **WHEN** the ticket's close has closed all its tabs
- **THEN** the ticket's workspace is closed, and a non-Done ticket's workspace remains untouched

### Requirement: Done archives the ticket's owning session

When the ticket reaches Done, the OpenCode session of its lifetime owning run SHALL be soft-archived through the documented OpenAPI, logged as an `owning_session_archived` event on the ticket's History. Archival SHALL be idempotent and fail-soft (a failure SHALL NOT fail the committed Done transition).

#### Scenario: Done archives the lifetime session

- **WHEN** the Test outcome advances the ticket to Done
- **THEN** the lifetime owning session is soft-archived and one `owning_session_archived` event is recorded on the ticket's History

#### Scenario: Done is not blocked by an archive failure

- **WHEN** the owning-session archive fails during the Done close
- **THEN** the Done transition stands, the failure is warned, and the close completes