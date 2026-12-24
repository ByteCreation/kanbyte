# Spec Delta

## MODIFIED Requirements

### Requirement: Full-flow coverage

KanByte SHALL provide a full-flow e2e suite walking ONE ticket through Brief → Spec → Tasks → execute → Review → Test → Done on a single unchanging reference, through the parity API with live-spawn mechanics on, covering the ticket lifecycle, the full todo status vocabulary, the gate and precondition refusals, the per-stage roster lifecycle, session naming, both rework branches (each stepping the same ticket back to Tasks), and the workspace close at Done — every Flow.drawio phase.

#### Scenario: The happy-path walk

- **WHEN** the suite runs from a fresh database
- **THEN** one ticket advances in place Brief → Spec → Tasks → execute → Review → Test → Done through the parity endpoints, its reference never changes across the walk, and it is born terminal at Done

#### Scenario: The review rework branch

- **WHEN** the review outcome is `rework` with record-only findings
- **THEN** the same ticket steps back to Tasks with the findings lineage-linked, the cycle re-runs the full forward path back through Review to Test, and the ticket's history stays intact on its one reference

#### Scenario: The test-failure branch

- **WHEN** the Test#1 set contains a failing test
- **THEN** the same ticket steps back to Tasks carrying the failed-test findings (record-only), the fix re-runs forward through Review to a second Test pass, and the all-passing Test#2 advances the same ticket to its born-terminal Done