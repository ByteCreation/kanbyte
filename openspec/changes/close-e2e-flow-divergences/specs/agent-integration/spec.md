# Spec Delta

## Purpose

Closes divergence 2 from the e2e flow suite: the spawn idempotency guard is roster-context-aware, so a `go` on an authored Tasks ticket spawns the execute roster and swaps the same-ticket rosters — meeting the `align-agent-lifecycle` "execute → TASK-EXECUTOR pair" requirement on the main path.

## ADDED Requirements

### Requirement: Roster spawns are idempotent per roster context

The spawn idempotency guard SHALL be keyed to the target roster, not merely to the ticket: a stage trigger is a no-op only when the rosters it would spawn already have runs on the ticket. A ticket carrying one roster's runs (the tasks-authoring pair from create-tasks) SHALL still spawn a different roster context (the execute TASK-EXECUTOR pair) on `go`, archiving the outgoing same-ticket roster as the incoming one lands.

#### Scenario: Go on an authored Tasks ticket spawns the execute roster

- **WHEN** `go` fires on a Tasks ticket that already has TASK-BUILDER/REVIEWER runs from create-tasks
- **THEN** the TASK-EXECUTOR/TASK-EXECUTOR-REVIEWER roster spawns (the guard does not skip on the authoring runs) and the authoring pair archives as the execute roster lands

#### Scenario: A retried go for the same roster is a no-op

- **WHEN** `go` fires twice on a ticket for the same roster context
- **THEN** the second `go` spawns nothing (the roster already has runs) — retry idempotency is preserved