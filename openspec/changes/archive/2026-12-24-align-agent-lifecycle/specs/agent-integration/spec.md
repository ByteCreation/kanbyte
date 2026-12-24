# Spec Delta

## Purpose

Aligns the agent lifecycle with the flow diagram and the owner's directive: a lifetime ticket agent created at brief creation, per-stage rosters in their correct groups, and full closure at Done — every closed agent removed from tab/group/opencode.

## ADDED Requirements

### Requirement: Lifetime ticket agent

When a brief ticket is created, KanByte SHALL spawn the chain's owning agent (OpenCode session + herdr tab in the brief ticket's workspace + owning run) — gated by the live-spawn setting, fail-soft, idempotent per chain. The owning run SHALL survive every stage transition and be archived only at chain close. This supersedes the per-Go owning session of the live-spawn change.

#### Scenario: Brief creation spawns the lifetime agent

- **WHEN** a brief ticket is created with live spawn enabled
- **THEN** the chain's owning agent exists in OpenCode and in a herdr tab in the brief ticket's workspace, and its run is recorded on the chain root

#### Scenario: Stage transitions preserve the agent

- **WHEN** the chain advances through spec/tasks/review/test triggers
- **THEN** the lifetime owning run and its tab survive, and no second owning run is minted for the chain

### Requirement: Stage triggers prompt the lifetime agent

Green light, create-spec, create-tasks, and Go triggers SHALL deliver the versioned stage prompt to the lifetime owning agent's session (the header carrying the lifetime run's id). Outcome endpoints stay agent-initiated.

#### Scenario: A stage trigger prompts the persistent agent

- **WHEN** a stage trigger fires on a chain with a lifetime agent
- **THEN** the stage prompt is delivered to the lifetime agent's session, not to a freshly created one

### Requirement: Every stage spawns its diagram roster in its group

Each stage trigger SHALL spawn the flow diagram's roster for that stage (brief → BRIEF-REVIEWER; spec → SPEC-WRITER/REVIEWER; tasks authoring → TASK-BUILDER/REVIEWER; execute → TASK-EXECUTOR pair; review → REVIEWER pair; test → TEST pair), each tab landing in the stage ticket's herdr workspace. Previous-stage rosters archive with their tabs closed at the next trigger, as specified.

#### Scenario: Spec trigger swaps rosters

- **WHEN** the create-spec trigger fires
- **THEN** BRIEF-REVIEWER's tab is closed and its session archived, and SPEC-WRITER/REVIEWER spawn as tabs in the spec ticket's workspace

### Requirement: Done closes every agent of the chain

When the Done ticket is born, chain close SHALL close every live agent of the chain: every stage roster (tab closed + session soft-archived — including the final stage's) AND the lifetime owning agent (tab closed + session archived). Fail-soft per item and idempotent. This supersedes the owning-tab survival reading.

#### Scenario: Done cleans the whole chain

- **WHEN** the test outcome advances to Done
- **THEN** the TEST-* roster and the lifetime agent have their tabs closed and sessions archived, and the Done transition's response stands regardless

### Requirement: Done removes the chain's workspaces

After the chain's agent tabs are closed, KanByte SHALL close the chain's herdr workspaces (label-resolved per the chain's ticket references). This SUPERSEDES the never-close-workspaces requirement at Done: workspaces stay open for every non-Done ticket; at chain end the empty groups are removed so the user is not overwhelmed.

#### Scenario: Workspaces vanish at chain end

- **WHEN** chain close has closed all the chain's tabs
- **THEN** the chain's workspaces are closed, and a non-Done ticket's workspace remains untouched