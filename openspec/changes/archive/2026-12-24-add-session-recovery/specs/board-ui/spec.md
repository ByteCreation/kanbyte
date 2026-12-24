# Spec Delta

## Purpose

The board-side recovery surface: a launch-icon menu on actionable cards managing the ticket's sessions — reconnect, restart, model choice — over the recovery endpoints.

## ADDED Requirements

### Requirement: Launch menu control on cards

Every actionable (non-Done) card SHALL render a launch (rocket) icon control on its footer control row that opens a session-management menu. Done cards SHALL render no launch control. The menu SHALL list the ticket's runs (owning run first, then live roster runs) with status, session name, tab presence, and session availability, and SHALL offer per-run Reconnect and Start-new-session actions plus a model choice for restart.

#### Scenario: The menu opens on an actionable card

- **WHEN** the user presses a card's launch icon
- **THEN** the session-management menu lists the ticket's runs with their state and recovery actions

#### Scenario: Done card has no launch control

- **WHEN** a Done card renders
- **THEN** no launch control appears (the footer prohibition applies)

### Requirement: Recovery actions from the menu

Choosing Reconnect SHALL call the reconnect-session parity endpoint and Choosing Start-new-session SHALL call restart-session (with the chosen model when picked); the menu SHALL reflect the result after the reload (server is truth), toast failures through the shared channel, and offer restart when reconnect refuses an unavailable session. The endpoint shown in the menu SHALL be the current global endpoint, read-only.

#### Scenario: Restart with a model choice

- **WHEN** the user starts a new session for a run, picking a registry model
- **THEN** restart posts with that model, the menu reflects the new run after reload, and a `session_recovered` event shows in History

#### Scenario: Reconnect refused

- **WHEN** Reconnect is chosen for a run whose session is unavailable
- **THEN** the 409 toasts and the menu offers Start-new-session for that run