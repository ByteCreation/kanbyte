# Spec Delta

## Purpose

Defines how KanByte agents and their sub-agent rosters run each stage ticket: ownership and session naming, roster naming with thinking-level fallback, herdr tab lifecycle, versioned prompts, supervision, and run control.

## ADDED Requirements

### Requirement: Owning agent and session naming

Each stage ticket SHALL have an owning KanByte agent paired with the ticket through its history; the owning agent SHALL rename its session to the ticket reference plus a very short title.

#### Scenario: Session rename on acceptance

- **WHEN** a stage ticket is accepted by its owning agent
- **THEN** the session is renamed to "<REF> <very short title>"

### Requirement: Sub-agent roster with thinking fallback

The owning KanByte agent SHALL spawn a builder on default thinking and a reviewer on high thinking "if available", naming sub-agents "<REF> <ROLE-IN-CAPS> <name>", adding them to the herdr session just after itself, and iterating until the reviewer signs off. When high thinking is unavailable the reviewer SHALL fall back to the best available level and record the fallback as an event.

#### Scenario: Roster spawn and sign-off iteration

- **WHEN** a stage ticket begins execution
- **THEN** builder and reviewer sub-agents are spawned with the naming convention and each sign-off iteration is logged

#### Scenario: High thinking unavailable

- **WHEN** high thinking is not available for the reviewer
- **THEN** the reviewer runs at the best available level and the fallback is logged

### Requirement: Per-stage sub-agent roster

Sub-agent names SHALL follow: BRIEF-REVIEWER (brief); SPEC-WRITER and SPEC-REVIEWER (spec); TASK-BUILDER and TASK-REVIEWER (tasks); TASK-EXECUTOR and TASK-EXECUTOR-REVIEWER (execute tasks); REVIEWER-BUILDER and REVIEWER-REVIEWER (execute review); TEST-BUILDER and TEST-REVIEWER (execute test).

#### Scenario: Stage roster naming

- **WHEN** sub-agents are spawned for any stage ticket
- **THEN** their session names use the stage's roster names in the "<REF> <ROLE-IN-CAPS> <name>" convention

### Requirement: Previous-stage sub-agent archival

Starting a stage SHALL archive the previous stage's sub-agents and close their herdr tabs, logging each archival.

#### Scenario: Stage advance archival

- **WHEN** the next stage ticket is triggered
- **THEN** prior sub-agents are archived, their herdr tabs closed, and events logged

### Requirement: Versioned stage prompts

Stage prompts (seeded from the Flow diagram) SHALL be stored in the database and versioned; an edit appends a new version used by subsequent runs.

#### Scenario: Prompt edit

- **WHEN** a stage prompt is edited
- **THEN** a new version is appended and subsequent runs use it

### Requirement: Heartbeat and supervisor sweep

Agent runs SHALL write heartbeats while active; a scheduled sweep SHALL detect runs silent beyond a timeout, mark them stalled, and surface the stall on the card. Stage transitions SHALL be idempotent so a retried run never duplicates artifacts.

#### Scenario: Stalled run surfaced

- **WHEN** a run misses heartbeats beyond the timeout
- **THEN** the sweep marks it stalled and the card shows the stall state

### Requirement: Automatic stall recovery

On a stalled run the supervisor SHALL nudge the agent with a prompt, and if the run remains unresponsive SHALL retry or regenerate the AgentRun carrying the ticket history; every attempt SHALL be logged. Recovery SHALL NOT apply to gated stops.

#### Scenario: Nudge resumes a stalled run

- **WHEN** a run stalls and the nudge prompt receives a response
- **THEN** the run continues and the recovery event is logged

#### Scenario: Regeneration after failed nudge

- **WHEN** a nudged run remains unresponsive
- **THEN** a new AgentRun is regenerated carrying the ticket history, without duplicating artifacts

#### Scenario: Idempotent retry

- **WHEN** a stalled run is retried
- **THEN** no duplicate artifacts or tickets are created

### Requirement: Pause/resume and message injection

The system SHALL pause a run on pause, resume on unpause, and inject typed messages into the executing agent's session, logging both as events.

#### Scenario: Message injected

- **WHEN** a message is sent from the todo popup
- **THEN** the agent receives it and an event is logged