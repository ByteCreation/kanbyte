# history-and-event-log Specification

## Purpose

Keeps an append-only record of everything that happens to a ticket — the single source of truth for History — and exposes it through the History dropdown.

## Requirements

### Requirement: Append-only event capture

The system SHALL record an event for: ticket creation, human green light, every stage trigger with actor channel, artifact version append, stage prompt version append, todo status change, pause/resume, injected message, sub-agent spawn/archive/rename, reviewer sign-off iteration, ticket close, rework-ticket creation, stall detection, and stall-recovery attempt (nudge/retry/regenerate). Events SHALL be append-only and never edited or deleted.

#### Scenario: Trigger recorded with actor

- **WHEN** any stage action occurs
- **THEN** an event is appended with actor (human-UI / Overseer-Agent / KanByte agent / auto) and timestamp

#### Scenario: Sub-agent lifecycle recorded

- **WHEN** a sub-agent is spawned, renamed or archived
- **THEN** the lifecycle event is appended to the owning ticket's log

### Requirement: History view with database reference

The History dropdown SHALL render the ticket's event timeline and SHALL show the ticket's database reference at the bottom for direct database lookup.

#### Scenario: Opening History

- **WHEN** the user opens History on a card
- **THEN** the timeline renders and the database reference is displayed
