# Spec Delta

## Purpose

Closes divergence 1 from the e2e flow suite: every stage-action refusal is audit-logged, including the payload-driven rework refusals that today return a bare 422.

## ADDED Requirements

### Requirement: Every stage-action refusal is audit-logged

Every refusal of a stage action SHALL log a `stage_action_refused` event on the source ticket before returning 422 — the green-light gate, the execution-complete precondition, and the payload-driven rework refusals (review-outcome and test-outcome rework attempted with no findings). No stage-action refusal SHALL be silent.

#### Scenario: Rework without findings is audited

- **WHEN** a review-outcome or test-outcome rework is attempted with no findings todo
- **THEN** the action is refused (422) and a `stage_action_refused` event is logged on the source ticket

#### Scenario: The gate and precondition refusals stay audited

- **WHEN** create-spec fires before the green light, or execution-complete fires with incomplete todos
- **THEN** each refusal logs `stage_action_refused` and returns 422, with the ticket state unchanged