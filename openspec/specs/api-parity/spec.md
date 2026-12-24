# api-parity Specification

## Purpose

Guarantees agents and humans see and change identical state: every UI capability has a corresponding API, and both paths are proven equivalent by contract tests.

## Requirements

### Requirement: Full API parity via published matrix

Every UI capability SHALL be exposed as a REST/JSON API, described by a published parity matrix mapping control → endpoint → pre-state → state delta → events emitted.

#### Scenario: Matrix coverage

- **WHEN** the parity matrix is reviewed
- **THEN** every UI control maps to at least one endpoint and every endpoint to its trigger

### Requirement: Dual-path contract equality

Each action SHALL be contract-tested via both the UI path and the API path, asserting identical resulting state and identical event-log shape, with only the actor field differing.

#### Scenario: Stage trigger via both paths

- **WHEN** the same stage trigger is performed via UI and via API on equivalent state
- **THEN** resulting state and event-log shape match, differing only in actor

#### Scenario: Todo pause via both paths

- **WHEN** pause is performed via the todo popup and via API on equivalent state
- **THEN** resulting state and event-log shape match, differing only in actor

### Requirement: Agent-facing documentation

The repo SHALL carry MD documentation teaching agents how to use the application (endpoints, conventions, scoped tokens, parity matrix), updated in the same change that alters the API.

#### Scenario: Docs updated with API change

- **WHEN** a change adds or alters an endpoint
- **THEN** the agent documentation is updated in the same change

### Requirement: Scoped agent credentials

Agents SHALL authenticate with scoped tokens granting read/write access to the same resources the UI uses; no privileged human-only path may exist.

#### Scenario: Agent write visible to UI

- **WHEN** an agent with a scoped token updates a todo status
- **THEN** the change is visible to the UI through the same resources and endpoints
