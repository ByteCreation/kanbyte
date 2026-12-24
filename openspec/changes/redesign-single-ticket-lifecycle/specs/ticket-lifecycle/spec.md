# Spec Delta

## REMOVED Requirements

### Requirement: Ticket status lifecycle

**Reason**: The chain model's status lifecycle included a `closed` status (set when a successor ticket was generated) and marked a "predecessor" ticket in-progress only until its successor appeared. The single-ticket model never mints successors and never closes a ticket mid-lifecycle, so this requirement is retired.

**Migration**: Replaced by the ADDED "Single-ticket status lifecycle" requirement, which defines the status set without `closed` and describes in-place stage advancement on the one reference.

## MODIFIED Requirements

### Requirement: Done is terminal and preserved

When a ticket reaches the Done stage it SHALL be terminal: no further action SHALL be accepted on it, and the ticket and all of its data SHALL remain in the database. There is no separate "Done ticket" — Done is the final stage of the one ticket.

#### Scenario: Done reached

- **WHEN** all tests pass and the ticket advances to the Done stage
- **THEN** no further action is accepted on the ticket and all its data remain queryable

### Requirement: Restart via Brief

At any point the Brief action SHALL reset the ticket to the Brief stage on its one reference, preserving its full history (events and versioned artifacts) and appending a fresh Brief artifact version. No new ticket is created; everything learned is already on the ticket.

#### Scenario: Brief restart from a later stage

- **WHEN** the Brief action is triggered on a ticket at the Tasks stage or later
- **THEN** the same ticket resets to the Brief stage (status pending), its history stays intact, and a new Brief artifact version is appended

## ADDED Requirements

### Requirement: Single-ticket status lifecycle

A ticket SHALL carry a status from: pending (created, or landed at a stage boundary awaiting its next gate or Go), green-lit (eligible for spec generation), in-progress (the current stage's execution started via Go), done (terminal), inactive (soft-deleted). The `closed` status is retired: a ticket advances its stage in place (Brief→Spec→Tasks→Review→Test→Done) on its one reference and is never closed by a successor.

#### Scenario: Ticket advances stage in place

- **WHEN** a stage-advancement trigger fires on a ticket
- **THEN** the same ticket moves to the next stage on its one reference — landing ready for its next gate or Go — and no successor ticket is created

#### Scenario: Go starts stage execution

- **WHEN** Go is triggered on a Tasks, Review, or Test ticket
- **THEN** the ticket is marked in-progress and the stage-triggered execution event is logged on it

#### Scenario: Green light marks eligibility

- **WHEN** the human green-lights a pending Brief ticket
- **THEN** the ticket becomes green-lit and eligible for spec generation, still on the same reference

### Requirement: One reference across the lifecycle

A ticket SHALL keep its unique reference (`<REF>`) unchanged across every stage of its lifecycle — Brief through Done. No successor ticket is ever minted; all stages, artifacts, events, todos, and agent runs accumulate on the one ticket.

#### Scenario: Reference never changes

- **WHEN** a ticket advances from Brief to Spec to Tasks and beyond
- **THEN** its reference stays the same at every stage and all of its history remains queryable on that one ticket