# Spec Delta

## MODIFIED Requirements

### Requirement: Append-only event capture

The system SHALL record an event for: ticket creation, human green light, every stage trigger with actor channel (including in-place stage advancement and a step-back-to-Tasks rework on the same ticket), artifact version append, stage prompt version append, todo status change, pause/resume, injected message, sub-agent spawn/archive/rename, reviewer sign-off iteration, stall detection, and stall-recovery attempt (nudge/retry/regenerate). Events SHALL be append-only and never edited or deleted.

#### Scenario: Trigger recorded with actor

- **WHEN** any stage action occurs
- **THEN** an event is appended with actor (human-UI / Overseer-Agent / KanByte agent / auto) and timestamp

#### Scenario: Sub-agent lifecycle recorded

- **WHEN** a sub-agent is spawned, renamed or archived
- **THEN** the lifecycle event is appended to the owning ticket's log