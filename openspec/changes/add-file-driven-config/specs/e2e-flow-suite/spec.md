# Spec Delta

## Purpose

Extends the e2e suite to cover the first-start onboarding wizard and the Developer flush-cache button, and moves the suite's config-override mechanisms from the retired db/env tiers to the file tier (kanbyte.env) — with the spawn-off guarantee and the workspace-base behavior intact.

## ADDED Requirements

### Requirement: E2E covers onboarding + cache flush

The e2e suite SHALL cover: the first-start wizard (fresh instance → `/setup` → the min set → kanbyte.env written → the board usable) and the Developer flush-cache button (testid `settings-flush-cache`). The spawn-off guard's FALSE VALUE coincides with the new default, but its opt-in MECHANISM moves to the file tier — the suite still never spawns a real agent as a side effect. Workspace-base behavior (`E2E_FF_WS_BASE`) is unchanged.

#### Scenario: The wizard flows end to end

- **WHEN** the e2e suite runs against a fresh instance with no kanbyte.env
- **THEN** the wizard collects the min set, kanbyte.env is written, and the board renders — with no agent ever spawned (the guard's false default stands)

#### Scenario: The flush button is covered

- **WHEN** the e2e suite presses the Developer flush-cache button
- **THEN** the endpoint re-reads the file and the test asserts the reported state — spawn-off standing throughout

### Requirement: E2E config-override mechanisms move to the file tier

The e2e suite's config-override mechanisms SHALL move to the file tier: per-run `KANBYTE_CONF` scratch kanbyte.env for BOTH webservers, the LIVE leg's spawn enablement via a migration-seeded or harness-written kanbyte.env, probe source assertions db→file, the Leg B post-clear fallback reworked (DELETE falls file→default), and the settings-page db-override premise reworked to the file tier. The full-flow webserver's env exports KEEP WORKING via first-load env seeding — NOT ripped out.

#### Scenario: The LIVE leg enables spawn through kanbyte.env

- **WHEN** the full-flow suite runs its LIVE leg
- **THEN** spawn enablement rides the migration-seeded or harness-written kanbyte.env (the webserver's env exports seed at first load), and the settings probe asserts source `file` after the write

#### Scenario: The settings tests assert the file tier

- **WHEN** the settings spec runs the live_spawn draft/clear test and the Leg B fallback probe
- **THEN** assertions pin source `file`/`default` (not `db`/`env`), and the post-clear fallback resolves file→default with the reworked semantics