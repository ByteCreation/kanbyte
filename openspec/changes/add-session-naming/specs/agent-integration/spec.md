# Spec Delta

## Purpose

Pins the OpenCode session naming vocabulary the owner directed — `{ref} {ticket type} {session identifier}` — across roster and owning sessions, with the terms established in the glossary and used throughout.

## ADDED Requirements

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