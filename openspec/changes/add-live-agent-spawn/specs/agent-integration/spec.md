# Spec Delta

## Purpose

Adds the live stage-execution spawn: how the Go trigger starts a ticket's owning KanByte agent and stage roster against a real OpenCode server, with fail-soft auditing — the production trigger the foundation's agent-integration service layer was built for but never wired.

## ADDED Requirements

### Requirement: Live stage-execution spawn

Starting a stage ticket's execution via the Go trigger SHALL, when live spawn is enabled, create the ticket's owning KanByte agent, pair it through its owning agent run, spawn the stage's roster, open herdr tabs, archive the previous stage's sub-agents, and deliver the stage's latest versioned prompt to the owning session. Spawn failures SHALL be audited fail-soft: the ticket transition stands and an `AgentSpawnFailed` event is logged on the ticket.

#### Scenario: Go spawns the owning agent and roster

- **WHEN** Go starts a Pending Tasks, Review, or Test ticket and live spawn is enabled with reachable adapters
- **THEN** the owning agent run (no role, OpenCode session id persisted) and the stage's roster runs exist, herdr tabs are opened for the owning agent and each sub-agent in roster order, the previous stage's sub-agents are archived, and the versioned stage prompt is delivered to the owning session

#### Scenario: Spawn is idempotent

- **WHEN** Go is pressed again on a ticket that already has agent runs
- **THEN** no additional sessions, runs, tabs, or events are created by the retry

#### Scenario: Spawn failure is fail-soft

- **WHEN** an adapter call fails during spawn
- **THEN** the ticket still transitions to in-progress with its trigger event, an `AgentSpawnFailed` event is logged on the ticket, and the Go request succeeds

#### Scenario: Disabled by default

- **WHEN** live spawn is not enabled
- **THEN** Go never attempts a spawn — no sessions, runs, tabs, or spawn events are created