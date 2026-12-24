# Spec Delta

## Purpose

Answers how an agent gets configured, how a configured agent is assigned to a ticket, and how config holds the available-agents pool and the API endpoint — the agent-identity model gap G4 reserved, and the reserved `agent.*` settings namespace consumed.

## ADDED Requirements

### Requirement: Agent registry

KanByte SHALL maintain a server-side registry of named agent configurations — unique name, role label, optional model pin, optional icon, enabled flag — persisted on the portable SQLite volume. The registry SHALL be readable/writable through parity endpoints (`GET`/`POST /api/agents`, `PATCH`/`DELETE /api/agents/{name}`) behind new scopes `agents:read` / `agents:write`, every mutation appending an `agent_registry_changed` audit event (`{action, name, fields}`).

#### Scenario: Configuring an agent

- **WHEN** a user POSTs a new agent `{name, role, model, icon}` through the parity endpoint
- **THEN** the agent exists in the registry, an `agent_registry_changed` event is logged with the request's actor, and the agent appears in the settings Agents group

#### Scenario: Deleting an unknown agent

- **WHEN** a caller DELETEs a name absent from the registry
- **THEN** the request is refused with 404 and no event is logged

### Requirement: Available agents and endpoint configuration

The registry SHALL be the available-agents pool. OpenCode endpoint configuration SHALL remain the single `opencode_api_url` setting (with `kanbyte_api_base` for the agents' callback); per-agent endpoints SHALL NOT exist — one kanbyte node talks to one OpenCode server.

#### Scenario: Endpoint configuration stays global

- **WHEN** a user looks for a per-agent endpoint setting
- **THEN** none exists; the endpoint is the global `opencode_api_url` setting, and the registry carries only the agent's model pin

### Requirement: Ticket agent assignment

A ticket SHALL carry an optional assigned agent (a registry name), settable through `POST /api/tickets/{ref}/assign-agent` (tickets:write; empty unassigns; 404 unknown; 409 Done), appending an `agent_assigned` event (`{agent, previous}`). At Go time the owning session's model pin SHALL resolve: assigned agent's pin → `agent.default_assigned`'s pin → global `opencode_model` → server default.

#### Scenario: Assigning an agent to a ticket

- **WHEN** a user assigns a configured agent to a non-Done ticket
- **THEN** the ticket carries the assignment, an `agent_assigned` event is logged, and a later Go spawns the owning session on the assigned agent's model pin

#### Scenario: Unassigned ticket falls back

- **WHEN** Go starts a ticket with no assigned agent
- **THEN** the pin resolves through `agent.default_assigned` then the global `opencode_model`, exactly as before this change

### Requirement: Avatar resolution closes gap G4

Todo-row and card-level avatars SHALL resolve the agent icon from the registry by `assigned_agent` name; unknown or missing names SHALL keep the documented initials/placeholder fallback. The card-level avatar SHALL render the ticket's assigned agent (it is no longer a permanent neutral placeholder).

#### Scenario: Assigned agent shows its icon

- **WHEN** a ticket is assigned to a registry agent with an icon
- **THEN** the card avatar renders that agent's icon, and todo rows naming that agent render it too

#### Scenario: Unknown name keeps the fallback

- **WHEN** a todo's `assigned_agent` names no registry agent
- **THEN** the row renders the documented initials fallback and nothing breaks