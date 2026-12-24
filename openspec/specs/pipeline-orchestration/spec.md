# pipeline-orchestration Specification

## Purpose

Defines the ticket's stage pipeline: the one ticket advances through its stages in place — Brief → Spec → Tasks → Review → Test → Done — with a single human green-light gate and built-in rework cycles instead of a linear pipeline.

## Requirements

### Requirement: Stage generation closes previous ticket

Generating a Spec ticket SHALL close the Brief ticket; Tasks closes Spec; Review closes Tasks; Test closes Review; Done closes Test. Each creation and close SHALL emit an event.

#### Scenario: Create Spec

- **WHEN** Create Spec is triggered on a Brief card
- **THEN** a Spec ticket is created, the Brief ticket is closed, and both events are logged

### Requirement: Human green-light gate

A Brief ticket SHALL require an explicit human green-light event before spec generation; the green light SHALL be a precondition edge in the pipeline and itself an event.

#### Scenario: Spec generation refused without green light

- **WHEN** Create Spec is triggered before the green light
- **THEN** the action is refused and a refusal event is logged

#### Scenario: Green light given

- **WHEN** the human green-lights the Brief ticket
- **THEN** the ticket becomes eligible for spec generation and the gate event is logged

### Requirement: Rework cycles

The pipeline SHALL allow cycles, not just forward edges: a review outcome SHALL either generate a Test ticket or a new Tasks ticket carrying the review gaps; a test outcome SHALL either generate a Done ticket or a new Tasks ticket carrying the failed-test gaps. Stage types may recur; chains SHALL NOT be assumed linear.

#### Scenario: Review finds gaps

- **WHEN** the review outcome records issues
- **THEN** a new Tasks ticket is created with finding-linked todos and the Review ticket is closed

#### Scenario: Tests pass

- **WHEN** all tests pass
- **THEN** a Done ticket is generated and the Test ticket is closed

### Requirement: Ungated stages auto-advance

When a stage completes and its transition is not gated, the system SHALL automatically trigger the next stage action, logging the trigger with actor `auto`, continuing until a gate or a terminal state is reached.

#### Scenario: Auto-advance after tasks executed

- **WHEN** all todos on a Tasks ticket are executed and the transition is not gated
- **THEN** the Review stage action is triggered automatically and the trigger event is logged

### Requirement: Gates stop progression

Gated actions SHALL NOT auto-continue; the gate set is the human green-light gate and the terminal Done state. Only the explicit gate event releases progression, and gated stops are never recovered automatically.

#### Scenario: Green-light gate holds

- **WHEN** a Brief ticket awaits green light
- **THEN** no further stage action is triggered until the human green-light event

### Requirement: Dual-channel triggers

Every stage trigger SHALL be available both as a Web UI button (which generates a prompt to the KanByte agent that owns delivery for that ticket) and as an Overseer Agent API call, and the event log SHALL record the actor channel (human-UI or Overseer-Agent).

#### Scenario: Trigger via Overseer Agent API

- **WHEN** the Overseer Agent triggers a stage action via API
- **THEN** the same state change occurs as via UI and the event records the Overseer-Agent actor

#### Scenario: Button click prompts the owning agent

- **WHEN** a stage button (Create Spec, Create Tasks, Go) is clicked
- **THEN** a prompt is generated in the KanByte agent that owns delivery for that ticket and the trigger event is logged

### Requirement: Every stage-action refusal is audit-logged

Every refusal of a stage action SHALL log a `stage_action_refused` event on the source ticket before returning 422 — the green-light gate, the execution-complete precondition, and the payload-driven rework refusals (review-outcome and test-outcome rework attempted with no findings). No stage-action refusal SHALL be silent.

#### Scenario: Rework without findings is audited

- **WHEN** a review-outcome or test-outcome rework is attempted with no findings todo
- **THEN** the action is refused (422) and a `stage_action_refused` event is logged on the source ticket

#### Scenario: The gate and precondition refusals stay audited

- **WHEN** create-spec fires before the green light, or execution-complete fires with incomplete todos
- **THEN** each refusal logs `stage_action_refused` and returns 422, with the ticket state unchanged
