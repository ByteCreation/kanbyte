# Spec Delta

## Purpose

Proves the application works end to end: a full-flow e2e suite walks Brief → Done through the parity API with the live-spawn mechanics on, verifies the code the agents generate against a pinned contract — isolated, checked, deleted, rerunnable — and leaves the application and the developer's environment untouched.

## ADDED Requirements

### Requirement: Full-flow coverage

KanByte SHALL provide a full-flow e2e suite walking Brief → Spec → Tasks → execute → Review → Test → Done through the parity API with live-spawn mechanics on, covering the ticket lifecycle (pending → green-lit → in-progress → closed → done), the full todo status vocabulary (including paused/resumed and record-only findings), the gate and auto-advance precondition refusals, the per-stage roster lifecycle, session naming, the rework branch, and chain close at Done — every Flow.drawio phase.

#### Scenario: The happy-path walk

- **WHEN** the suite runs from a fresh database
- **THEN** the chain Brief → Spec → Tasks → execute → Review → Test → Done completes through the parity endpoints, every predecessor ticket closes when its successor is generated, and the Done ticket is born terminal

#### Scenario: The rework branch

- **WHEN** the review outcome is `rework` with record-only findings
- **THEN** a rework Tasks ticket generates with the findings lineage-linked, the cycle executes back through review, and the graph stays cycle-safe

### Requirement: Generated-code isolation

Code generated during a run SHALL land only in the per-run isolated workspace. The kanbyte repository, the developer's real OpenCode server, and real herdr SHALL NOT be touched: isolation is structural (a shim or a dedicated server rooted at the workspace, a throwaway database, hermetic herdr), and the suite SHALL assert the repository git-clean before and after every run.

#### Scenario: The repo stays clean

- **WHEN** a run completes (pass or fail)
- **THEN** `git status --porcelain` on the kanbyte repository is empty, and no generated file exists outside the run's workspace

#### Scenario: The real environment stays untouched

- **WHEN** the suite runs in hermetic mode
- **THEN** the app talks only to the run's shim, no real OpenCode session is created, and no real herdr workspace or tab exists

### Requirement: Generated-code verification

The run's brief SHALL pin a deterministic artifact contract (exact workspace path, exact content, executable behavior). The suite SHALL verify the delivered artifact against that contract — file presence, content equality, executed output — record evidence, and fail the run on any mismatch.

#### Scenario: The artifact delivered as expected

- **WHEN** the execution stage delivers the proof artifact
- **THEN** the file exists with the exact pinned bytes, the executable prints the exact pinned output, and both the in-flow and the independent post-Done checks pass

#### Scenario: A mismatch fails the run

- **WHEN** the artifact is missing, has wrong bytes, or the executable outputs something else
- **THEN** the run fails with the diff recorded in the evidence log

### Requirement: Cleanup and rerunnability

The suite SHALL clean up after every run by default (trap: workspace removal, process teardown, stray checks; live mode additionally closes the run's herdr workspaces), so a second consecutive run passes with no manual steps and zero strays. An opt-in flag SHALL keep evidence for debugging.

#### Scenario: The two-run proof

- **WHEN** the suite runs twice back to back
- **THEN** both runs pass from zero state (fresh database, fresh workspace, references restarted) and the stray count is zero

### Requirement: Agent-runnable entry point

The suite SHALL run from a single documented command that boots the app, drives the flow, asserts every phase, and cleans up — env-driven ports and paths, per-phase PASS/FAIL output, and an evidence directory. An agent SHALL be able to execute it end to end without further instruction.

#### Scenario: One command, one verdict

- **WHEN** an agent runs the suite's entry command
- **THEN** the app boots on fresh state, every phase prints a verdict, the evidence bundle is written, and the exit code reflects the whole run

### Requirement: Live-agent leg (optional)

The suite SHALL support an optional live mode: a dedicated real OpenCode instance rooted at the workspace, with the harness supervising (polling to settled) instead of scripting agent work, verifying the same artifact contract. The live leg SHALL be documented as cost-bearing and non-gating.

#### Scenario: The live evidence run

- **WHEN** the suite runs with live mode enabled
- **THEN** real agents execute the chain in the isolated workspace, the harness supervises and verifies the same artifact contract, and the verdict is reported for adjudication rather than blocking the gate