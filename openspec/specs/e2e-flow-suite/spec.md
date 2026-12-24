# e2e-flow-suite Specification

## Purpose

Proves the application works end to end: a full-flow e2e suite walks Brief → Done through the parity API with the live-spawn mechanics on, verifies the code the agents generate against a pinned contract — isolated, checked, deleted, rerunnable — and leaves the application and the developer's environment untouched.

## Requirements

### Requirement: Full-flow coverage

KanByte SHALL provide a full-flow e2e suite walking Brief → Spec → Tasks → execute → Review → Test → Done through the parity API with live-spawn mechanics on, covering the ticket lifecycle (pending through done), the full todo status vocabulary (including paused/resumed and record-only findings), the gate and precondition refusals, the per-stage roster lifecycle, session naming, both rework branches (review and test-failure), and chain close at Done — every Flow.drawio phase.

#### Scenario: The happy-path walk

- **WHEN** the suite runs from a fresh database
- **THEN** the chain Brief → Spec → Tasks → execute → Review → Test → Done completes through the parity endpoints, every predecessor ticket closes when its successor is generated, and the Done ticket is born terminal

#### Scenario: The review rework branch

- **WHEN** the review outcome is `rework` with record-only findings
- **THEN** a rework Tasks ticket generates with the findings lineage-linked, the cycle executes back through review, and the graph stays cycle-safe

#### Scenario: The test-failure branch

- **WHEN** the Test#1 set contains a failing test
- **THEN** a rework Tasks ticket generates carrying the failed-test findings (record-only), the fix executes back through review to a second Test ticket, and the all-passing Test#2 advances to the born-terminal Done

### Requirement: Generated-code isolation

Code generated during a run SHALL land only in the per-run isolated workspace, structurally disjoint from the kanbyte project directory regardless of the generated code's language or framework. The kanbyte repository, the developer's real OpenCode server, and real herdr SHALL NOT be touched — isolation is structural (workspace-rooted server, throwaway database, hermetic herdr) — and the suite SHALL assert the repo git-clean and the workspace tree before and after every run.

#### Scenario: The repo stays clean

- **WHEN** a run completes (pass or fail)
- **THEN** `git status --porcelain` on the kanbyte repository is empty, and no generated file exists outside the run's workspace

#### Scenario: The real environment stays untouched

- **WHEN** the suite runs in hermetic mode
- **THEN** the app talks only to the run's shim, no real OpenCode session is created, and no real herdr workspace or tab exists

#### Scenario: Any language, any framework

- **WHEN** the generated code is a project of any language or framework
- **THEN** it lands entirely inside the workspace's work directory — the project directory is never written — and teardown removes it with the workspace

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

### Requirement: Settings coverage

KanByte SHALL verify every registry setting through both the settings page and its parity API endpoint: each of the 11 keys SHALL be enterable (a valid value saves with the db source, an invalid value refuses naming the key's rule, clearing falls back), the secret SHALL stay locked (valueless, writes refused), and behavior-driving settings' effects SHALL be observed (spawn gating, endpoint connection, pin chain, connection header). No setting SHALL be stored-but-inert.

#### Scenario: A setting entered through the page

- **WHEN** a user enters a value through the settings page's Save
- **THEN** one PUT fires through the parity endpoint, the row's source badge flips to db, and the value resolves

#### Scenario: A behavior-driving setting works as intended

- **WHEN** a behavior-driving setting is set (endpoint URL, model pin, spawn gate)
- **THEN** its effect is observed — the app connects to the configured endpoint, the pin chain resolves the model, the spawn gates — never stored-but-inert

#### Scenario: The secret stays locked

- **WHEN** a write is attempted on the secret key
- **THEN** it refuses (404) and the value is never served

### Requirement: WebUI parity

The WebUI SHALL be tested against the app as served, and the parity invariant SHALL hold end to end: every board-UI control SHALL map to an agent-operable parity endpoint (the E-gate coverage check, no drift), and the UI path and the API path SHALL produce identical state and event-log shape with only the actor differing (the dual-path contract). The suite SHALL run the WebUI specs, the E-gate coverage check, and the contract pilots as one leg.

#### Scenario: Every control has a door

- **WHEN** the E-gate coverage check runs
- **THEN** every route maps to a parity-matrix row and every board-ui control family is mapped — no phantom endpoint, no drift

#### Scenario: The two doors agree

- **WHEN** the same action is driven via the WebUI and via the API
- **THEN** the resulting state and event-log shape are identical and only the actor differs

### Requirement: Agent-runnable entry point

The suite SHALL run from a single documented command that boots the app, runs all three legs (API full-flow, settings, WebUI + parity), asserts every phase, and cleans up — env-driven ports and paths, per-leg PASS/FAIL output, and an evidence directory. An agent SHALL be able to execute it end to end without further instruction.

#### Scenario: One command, one verdict

- **WHEN** an agent runs the suite's entry command
- **THEN** the app boots on fresh state, all three legs run, every phase prints a verdict, the evidence bundle is written, and the exit code reflects the whole run

### Requirement: Live-agent leg (optional)

The suite SHALL support an optional live mode: a dedicated real OpenCode instance rooted at the workspace, with the harness supervising (polling to settled) instead of scripting agent work, verifying the same artifact contract. The live leg SHALL be documented as cost-bearing and non-gating.

#### Scenario: The live evidence run

- **WHEN** the suite runs with live mode enabled
- **THEN** real agents execute the ticket's stages in the isolated workspace, the harness supervises and verifies the same artifact contract, and the verdict is reported for adjudication rather than blocking the gate

### Requirement: E2E covers onboarding + cache flush

The e2e suite SHALL cover: the first-start wizard (fresh instance → `/setup` → the min set → kanbyte.env written → the board usable) and the Developer flush-cache button (testid `settings-flush-cache`). The spawn-off guard's FALSE VALUE coincides with the new default, but its opt-in MECHANISM moves to the file tier — the suite still never spawns a real agent as a side effect. Workspace-base behavior (`E2E_FF_WS_BASE`) is unchanged.

#### Scenario: The wizard flows end to end

- **WHEN** the e2e suite runs against a fresh instance with no kanbyte.env
- **THEN** the wizard collects the min set, kanbyte.env is written, and the board renders — with no agent ever spawned (the guard's false default stands)

#### Scenario: The flush button is covered

- **WHEN** the e2e suite presses the Developer flush-cache button
- **THEN** the endpoint re-reads the file and the test asserts the reported state — spawn-off standing throughout

### Requirement: E2E config-override mechanisms move to the file tier

The e2e suite's config-override mechanisms SHALL move to the file tier: per-run `KANBYTE_ENV` scratch kanbyte.env for BOTH webservers, the LIVE leg's spawn enablement via a migration-seeded or harness-written kanbyte.env, probe source assertions db→file, the Leg B post-clear fallback reworked (DELETE falls file→default), and the settings-page db-override premise reworked to the file tier. The full-flow webserver's env exports KEEP WORKING via first-load env seeding — NOT ripped out.

#### Scenario: The LIVE leg enables spawn through kanbyte.env

- **WHEN** the full-flow suite runs its LIVE leg
- **THEN** spawn enablement rides the migration-seeded or harness-written kanbyte.env (the webserver's env exports seed at first load), and the settings probe asserts source `file` after the write

#### Scenario: The settings tests assert the file tier

- **WHEN** the settings spec runs the live_spawn draft/clear test and the Leg B fallback probe
- **THEN** assertions pin source `file`/`default` (not `db`/`env`), and the post-clear fallback resolves file→default with the reworked semantics
