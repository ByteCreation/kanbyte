# Spec Delta

## MODIFIED Requirements

### Requirement: Ticket agent assignment

A ticket SHALL carry an optional assigned agent (a registry name), settable
through `POST /api/tickets/{ref}/assign-agent` (tickets:write; empty unassigns;
404 unknown; 409 Done), appending an `agent_assigned` event (`{agent, previous}`).
The model pin SHALL resolve per stage: the stage's selected model (if any) → the
assigned agent's pin → `agent.default_assigned`'s pin → global `opencode_model`
(Default model) → server default. The stage threads through every resolution
site.

#### Scenario: Assigning an agent to a ticket

- **WHEN** a user assigns a configured agent to a non-Done ticket and no stage model is selected
- **THEN** the ticket carries the assignment, an `agent_assigned` event is logged, and a later Go spawns the owning session on the assigned agent's model pin

#### Scenario: A selected stage model takes precedence

- **WHEN** a stage's model is selected and that stage spawns
- **THEN** the spawned agent uses the stage's model, overriding the assigned agent's pin (the owner's absolute precedence) — and the Done-close archival uses the Done stage's model

#### Scenario: Unassigned ticket falls back

- **WHEN** Go starts a ticket with no assigned agent and no stage model selected
- **THEN** the pin resolves through `agent.default_assigned` then the global `opencode_model`, exactly as before this change