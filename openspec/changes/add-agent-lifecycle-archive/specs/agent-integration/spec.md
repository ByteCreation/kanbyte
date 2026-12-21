# Spec Delta

## Purpose

Completes the OpenCode agent lifecycle: every agent session kanbyte spawns is soft-archived through the OpenCode server's documented OpenAPI when its work is done — sub-agents at stage advance, owning agents at chain close — with no CLI shortcuts for session operations and no hard deletes.

## ADDED Requirements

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

- **WHEN** an owning session is archived at chain close
- **THEN** an `owning_session_archived` event is stored in the canonical wire shape `{seq, kind, stage, actor, detail, occurred_at}` on that ticket's History

### Requirement: Archival wiring adds no HTTP surface

The archival wiring SHALL NOT add routes, handlers, scopes, or UI controls — it is internal wiring of existing transitions. The parity matrix, the agent-facing API docs, and the dual-path contract surface SHALL be unchanged by this capability.

#### Scenario: Coverage checks stay green untouched

- **WHEN** this change lands
- **THEN** the parity-matrix coverage check passes with no new rows, and no new endpoint exists in the route surface