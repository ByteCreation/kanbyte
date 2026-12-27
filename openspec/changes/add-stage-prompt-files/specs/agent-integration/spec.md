# Spec Delta

## MODIFIED Requirements

### Requirement: Stage triggers prompt the lifetime agent

Green light, create-spec, create-tasks, and Go triggers SHALL deliver the
resolved stage prompt — the project's committed prompt file for that stage when
present and non-blank, otherwise the app's stock default — to the ticket's
lifetime agent's session (the header carrying the lifetime run's id). Outcome
endpoints stay agent-initiated.

#### Scenario: A stage trigger prompts the persistent agent

- **WHEN** a stage trigger fires on a ticket with a lifetime agent
- **THEN** the stage prompt is delivered to the lifetime agent's session, not to a freshly created one

#### Scenario: A project prompt file is the delivered prompt

- **WHEN** a stage trigger fires and the project's prompt file for that stage is non-blank
- **THEN** the delivered prompt is that file's content, not the stock default

### Requirement: Live stage-execution spawn

Starting a stage's execution via the Go trigger SHALL, when live spawn is
enabled, spawn the stage's roster, open herdr tabs, archive the previous stage's
sub-agents, and deliver the stage prompt to the ticket's existing lifetime
owning-agent session. Go SHALL NOT create or re-pair an owning agent. Spawn
failures SHALL be audited fail-soft: the ticket transition stands and an
`AgentSpawnFailed` event is logged on the ticket.

#### Scenario: Go spawns the roster and prompts the lifetime agent

- **WHEN** Go starts a Pending Tasks, Review, or Test ticket and live spawn is enabled with reachable adapters
- **THEN** the stage's roster runs exist, herdr tabs are opened for each sub-agent in roster order, the previous stage's sub-agents are archived, and the stage prompt is delivered to the ticket's existing lifetime owning-agent session — the trigger creates and re-pairs no owning agent (a ticket whose history predates its lifetime agent gets the lifetime agent ensured here, never a fresh per-stage owning agent)

#### Scenario: Spawn is idempotent

- **WHEN** Go is pressed again on a ticket that already has agent runs
- **THEN** no additional sessions, runs, tabs, or events are created by the retry

#### Scenario: Spawn failure is fail-soft

- **WHEN** an adapter call fails during spawn
- **THEN** the ticket still transitions to in-progress with its trigger event, an `AgentSpawnFailed` event is logged on the ticket, and the Go request succeeds

#### Scenario: Disabled by default

- **WHEN** live spawn is not enabled
- **THEN** Go never attempts a spawn — no sessions, runs, tabs, or spawn events are created

## REMOVED Requirements

### Requirement: Versioned stage prompts

**Reason**: Stage prompts are no longer stored in the database or versioned there — they are project-committed markdown files (the stage-prompts capability), with customization history managed by the project's git. DB storage plus version-append auditing is superseded.

**Migration**: The `stage_prompts` table and its migration stay (forward-only, no data loss; rows go inert). The DB store, the `kanbyte:seed-prompts` seeder (replaced by `kanbyte:prompts-init`), and the `stage_prompt_version_appended` event kind are retired (the history-and-event-log delta drops the event). The prompts endpoints move to the stage-prompts capability: reads gain a `project`/`default` source and drop the DB `version`, `GET /api/prompts/{stage}/versions` is retired, and `PUT` / `restore-default` write endpoints join behind a new `prompts:write` scope.