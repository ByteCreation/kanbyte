# Spec Delta

## ADDED Requirements

### Requirement: Stage advancement is in place

A stage trigger SHALL transition the ticket to the next stage on its one reference — it SHALL NOT mint a successor ticket, close the current ticket, or record a chain edge. Each advancement SHALL emit a stage-triggered event on the ticket.

#### Scenario: Create Spec advances the stage

- **WHEN** Create Spec is triggered on a ticket at the Brief stage
- **THEN** the same ticket moves to the Spec stage, a stage-triggered event is logged, and no new ticket is created

#### Scenario: No successor is ever minted

- **WHEN** any stage trigger fires
- **THEN** the ticket's reference is unchanged and no second ticket exists for that work

## MODIFIED Requirements

### Requirement: Rework cycles

The pipeline SHALL allow cycles, not just forward edges: a review outcome SHALL either advance the ticket to the Test stage or step it back to Tasks carrying the review gaps, and a test outcome SHALL either advance it to Done or step it back to Tasks carrying the failed-test gaps. A stepped-back ticket re-runs the full forward path (Tasks→Review→Test). Progression SHALL NOT be assumed linear.

#### Scenario: Review finds gaps

- **WHEN** the review outcome records issues
- **THEN** the same ticket steps back to the Tasks stage with finding-linked todos and no rework ticket is created

#### Scenario: Tests pass

- **WHEN** all tests pass
- **THEN** the same ticket advances to the Done stage

### Requirement: Ungated stages auto-advance

When a stage completes and its transition is not gated, the system SHALL automatically trigger the next stage action on the same ticket, logging the trigger with actor `auto`, continuing until a gate or a terminal state is reached.

#### Scenario: Auto-advance after tasks executed

- **WHEN** all todos on a ticket's Tasks stage are executed and the transition is not gated
- **THEN** the Review stage action is triggered automatically on the same ticket and the trigger event is logged

## REMOVED Requirements

### Requirement: Stage generation closes previous ticket

**Reason**: The chain model minted a successor ticket per stage and closed the predecessor (Brief→Spec→Tasks→Review→Test→Done each on its own `<REF>`). The single-ticket model advances stages in place on one reference, so there is no successor to generate and no predecessor to close.

**Migration**: Replaced by "Stage advancement is in place" — a stage trigger transitions the ticket's stage and emits a stage-triggered event; no ticket is ever closed by a successor, and chain edges (`Generated`/`ClosedBy`/`Origin`) are no longer written.