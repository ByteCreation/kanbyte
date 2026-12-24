# Spec Delta

## Purpose

Places every herdr session a ticket spawns inside a workspace labeled with the ticket's reference — the ticket becomes the group by which the user finds all of its agents — while keeping herdr degradation, archival, and the spawn gates exactly as specified.

## ADDED Requirements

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