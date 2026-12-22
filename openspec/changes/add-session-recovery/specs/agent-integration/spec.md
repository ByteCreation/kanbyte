# Spec Delta

## Purpose

Gives an incomplete ticket's sessions a recovery path: detect availability, reconnect a still-available session, restart with a fresh one, and make automatic stall recovery as visible as manual — every closure recoverable.

## ADDED Requirements

### Requirement: Session availability detection

KanByte SHALL be able to check whether an OpenCode session is still available (exists and not archived) through the session driver's availability check, before any reconnect. The check SHALL be fail-soft (a failing endpoint reads as unavailable, never as an error that blocks recovery).

#### Scenario: An available session

- **WHEN** the owning run's session exists and is not archived
- **THEN** the availability check reports available, and reconnect is offered

#### Scenario: An archived or missing session

- **WHEN** the session is archived or the endpoint cannot be reached
- **THEN** the check reports unavailable, and restart is the recovery path

### Requirement: Reconnect a ticket's session

KanByte SHALL expose `POST /api/tickets/{ref}/reconnect-session` (tickets:write; optional `run_id`, defaulting to the owning run): when the run's session is available, its herdr tab SHALL be (re)opened in the ticket's workspace bound to that session and attached to the run — no new prompt, no new session. The action SHALL be idempotent, SHALL refuse Done and unavailable sessions with 409, and SHALL log a `session_recovered` event (`{action: "reconnected"}`).

#### Scenario: Reconnecting a session closed in herdr

- **WHEN** a user reconnects a ticket whose session is still available but whose herdr tab is closed
- **THEN** a tab bound to that session opens in the ticket's workspace, the run carries the tab handle, and a `session_recovered` event is logged

#### Scenario: Unavailable session refuses reconnect

- **WHEN** reconnect is requested for a run whose session is archived or missing
- **THEN** the request is refused with 409 (the UI offers restart) and no tab or event is produced

### Requirement: Restart a ticket's session with a fresh one

KanByte SHALL expose `POST /api/tickets/{ref}/restart-session` (tickets:write; optional `run_id` + `model`): a fresh OpenCode session on the chosen model (else the pin chain) SHALL be created, re-paired to the ticket as a new run record carrying the ticket history, and given its herdr tab in the ticket's workspace. The action SHALL refuse Done with 409, malformed models with 422, SHALL be fail-soft on herdr failure, and SHALL log a `session_recovered` event (`{action: "restarted"}`).

#### Scenario: Restarting after the session is gone

- **WHEN** a user restarts a ticket whose session is unavailable, choosing a model
- **THEN** a new session on that model spawns, the new run carries the ticket history, a tab opens in the ticket's workspace, and a `session_recovered` event is logged

### Requirement: Automatic stall recovery restores the herdr tab

A stall-recovered (regenerated) run SHALL have its herdr tab restored in the ticket's workspace through the same binding mechanism — fail-soft (a herdr failure never fails the regeneration) — so automatic recovery is as visible and recoverable as manual recovery. The existing stall events and ledger stand unchanged.

#### Scenario: A stalled run regenerates visibly

- **WHEN** the supervisor regenerates a stalled run
- **THEN** the regenerated run's tab opens in the ticket's workspace bound to its new session, and the regeneration succeeds even if the tab step fails