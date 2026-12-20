# Spec Delta

## Purpose

Defines the ticket chain: each stage generates the next ticket and closes the previous one, with a single human green-light gate and built-in rework cycles instead of a linear pipeline.

## ADDED Requirements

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

### Requirement: Dual-channel triggers

Every stage trigger SHALL be available both as a UI button and as an API call, and the event log SHALL record the actor channel (human-UI or overseer-API).

#### Scenario: Trigger via API

- **WHEN** an overseer triggers a stage action via API
- **THEN** the same state change occurs as via UI and the event records the overseer-API actor