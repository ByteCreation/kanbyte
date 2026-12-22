# Spec Delta

## Purpose

The board-side surface for agent assignment: an Assign control on actionable cards and a card avatar that renders the assigned agent's registry icon (gap G4 closure).

## ADDED Requirements

### Requirement: Assign control on cards

Every non-terminal card SHALL offer an Assign control listing the enabled registry agents plus "unassigned"; choosing an agent SHALL set the ticket's assignment through the parity endpoint `POST /api/tickets/{ref}/assign-agent` and the control SHALL reflect the current assignment after the reload. Done cards SHALL render no Assign control.

#### Scenario: Assigning from the board

- **WHEN** the user picks a registry agent from a card's Assign control
- **THEN** the assignment posts through the parity endpoint, an `agent_assigned` event is logged with actor `human-UI`, and the control shows the assignment after the reload

#### Scenario: Unassigning

- **WHEN** the user chooses "unassigned"
- **THEN** the assignment clears through the same endpoint and the control reflects it

### Requirement: Card avatar reflects the assigned agent

The card-level assigned avatar SHALL render the assigned registry agent's icon when the ticket has an assigned agent, and the documented fallback otherwise (todo rows keep resolving their own `assigned_agent` names the same way).

#### Scenario: Card avatar with an assignment

- **WHEN** a ticket is assigned to a registry agent with an icon
- **THEN** the card avatar renders that icon instead of the neutral placeholder

#### Scenario: No assignment

- **WHEN** a ticket has no assigned agent
- **THEN** the card avatar renders the documented neutral fallback