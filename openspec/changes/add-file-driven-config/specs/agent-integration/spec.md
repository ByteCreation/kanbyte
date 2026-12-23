# Spec Delta

## Purpose

Gives the live-spawn connection header the PROJECT DIRECTORY (the configured production docroot) — the deferred spawn-time workspace-injection fix, resolved via the documented steering mechanism — and reconciles it explicitly with the landed D1 workspace convention so TEST-output isolation is untouched.

## ADDED Requirements

### Requirement: The connection header carries the project docroot

The live-spawn connection header SHALL carry the resolved `project_dir` as the agents' production docroot — the "anything the agents do outputs in that directory" semantics. The OpenCode API IGNORES directory scoping, so the injection rides the documented steering mechanism (the connection header / ticket content), NEVER the API. Unset project_dir: the header ships without the line and warns (the spawn is not blocked — the gate and the min-config onboarding own readiness).

#### Scenario: A spawned agent knows its docroot

- **WHEN** a roster spawns with `project_dir` configured
- **THEN** the connection header tells the agent the project root it works in — no workspace path rides the API, exactly as the steering discipline requires

#### Scenario: Unset docroot degrades with a warning

- **WHEN** a spawn runs before onboarding set project_dir
- **THEN** the header ships without the docroot line, a warning records the gap, and the spawn proceeds (the existing fail-soft contract)

### Requirement: D1 reconciliation — production docroot, test isolation unchanged

`project_dir` SHALL configure the PRODUCTION docroot — D1's "agent PRODUCTION work happens in the project repo", made explicit configuration. TEST-output isolation is UNCHANGED: e2e/live-test output still goes to the workspace base (`E2E_FF_WS_BASE` / `<project>/.kanbyte/workspaces/<REF>/work/`), steered by ticket content / runbook — the landed D1 requirements are not contradicted. This requirement resolves the deferred spawn-time workspace-injection TODO.

#### Scenario: Test output stays isolated in-project

- **WHEN** a TEST agent runs against an in-project kanbyte instance
- **THEN** its generated output lands in that project's `.kanbyte/workspaces/<REF>/work/` (the D1 convention) while a PRODUCTION agent works the configured project_dir docroot

#### Scenario: The steering mechanism is unchanged

- **WHEN** kanbyte spawns an agent
- **THEN** no directory path travels through the API — direction rides the connection header / ticket content / runbook, exactly as the landed D1 requirements pin