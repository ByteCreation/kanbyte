# Spec Delta

## Purpose

Adds the IN-PROJECT deployment mode: a hidden `.kanbyte/` vendored subtree in any consuming project (tool / config / state / workspaces split), two-mode support with zero app-code divergence, self-contained packaging, the install/run/update/uninstall lifecycle, the D1 workspace generalization, and the reconciliation with the Docker deployment model.

## ADDED Requirements

### Requirement: In-project .kanbyte/ layout

A consuming project SHALL be able to carry kanbyte in a hidden `.kanbyte/` subtree: `VERSION` (the pinned release), `app/` (the vendored tool — binary, built frontend assets, Inertia views — immutable per version), `config/` (per-project env including secrets, gitignored), `state/` (SQLite database + logs, gitignored), `workspaces/` (isolated/TEST agent output, gitignored, per `<REF>/work/`). The subtree is gitignored like a vendor directory; committing the VERSION pin is optional.

#### Scenario: A project adopts kanbyte

- **WHEN** a consuming project installs kanbyte
- **THEN** `.kanbyte/` carries the pinned VERSION, the vendored app, the per-project config, the evolving state, and the isolated workspaces — and the project's git history never carries any of it (unless the VERSION pin is deliberately committed)

#### Scenario: The tool is separate from project code

- **WHEN** agent or human work happens in the project
- **THEN** kanbyte's tool, state, and test output never mix with project code — the subtree is part of the project and separate from it at the same time

### Requirement: Two modes, one codebase

kanbyte SHALL run in both ACTIVE-DEV mode (the source repo: built from source, repo-root `.env`, dev database, built assets — unchanged) and IN-PROJECT mode (the `.kanbyte/` vendored layout), with runtime paths (database, config, assets, state, logs, workspaces) deployment-configurable: no mode flag and no code divergence — the same binary and assets run in either layout, selected by per-deployment configuration.

#### Scenario: The same codebase runs in both layouts

- **WHEN** the identical kanbyte binary + assets run from the source repo and from a project's `.kanbyte/app/`
- **THEN** both serve the app with their own database, config, assets, state, and logs — no build variant, flag, or code branch distinguishes them

#### Scenario: Active-dev mode is untouched

- **WHEN** kanbyte runs from its source repo as it does today
- **THEN** nothing changes — repo-root `.env`, dev database, `public/build` assets, the existing dev workflow

### Requirement: Self-contained packaging

A kanbyte release SHALL be packageable from the source repo into a self-contained `.kanbyte/app/` payload — binary, built frontend assets (`public/`), and Inertia views (`resources/views/`) — plus a `VERSION` stamp. The payload SHALL require neither the source repo nor a build toolchain at runtime (migrations are compiled into the binary).

#### Scenario: A release becomes a vendored app

- **WHEN** a maintainer packages a release
- **THEN** the payload carries everything the binary needs to serve (views included) with a VERSION stamp, and a project can install it without kanbyte's source tree or a cargo/npm toolchain

### Requirement: Lifecycle — install, run, update, uninstall

Install SHALL scaffold `.kanbyte/` into a project (the `app/` payload, `config/.env` from a template with a generated `APP_KEY`, `state/` + `logs/`, `workspaces/`, the state anchor, a `.gitignore` entry). Run SHALL apply the compiled migrations then serve. Update SHALL replace `app/` + `VERSION` while preserving `config/` and `state/`, then migrate. Uninstall SHALL be a documented, destructive removal of `.kanbyte/`.

#### Scenario: Installing into a fresh project

- **WHEN** the install script runs against an empty project
- **THEN** `.kanbyte/` is complete and runnable — config holds the generated APP_KEY, state is anchored, the workspaces tree exists, and `.kanbyte/` is gitignored

#### Scenario: Updating preserves the instance

- **WHEN** a project updates kanbyte
- **THEN** `app/` + `VERSION` are replaced, `config/` and `state/` survive untouched, and the next start migrates the new schema — settings overrides, tickets, and history stand

### Requirement: Agent-output workspaces — D1 generalized

In IN-PROJECT mode, isolated/TEST agent output SHALL go to `<project>/.kanbyte/workspaces/<REF>/work/` (gitignored, disjoint from project code); agent PRODUCTION work happens in the project repo — generalizing D1. Steering is unchanged: workspace direction travels through ticket content / runbook convention, never the API. The active-dev e2e harness is unchanged (its workspace base stays environment-driven).

#### Scenario: Test output stays isolated in-project

- **WHEN** a TEST agent runs against an in-project kanbyte instance
- **THEN** its generated output lands in that project's `.kanbyte/workspaces/<REF>/work/` — never in the project code — while a PRODUCTION agent works the project repo

#### Scenario: The steering mechanism is unchanged

- **WHEN** kanbyte spawns an agent
- **THEN** no workspace path travels through the API — direction rides the ticket content / convention, exactly as in active-dev mode

### Requirement: Deployment-model reconciliation

The `.kanbyte/` layout SHALL map 1:1 onto the Docker model — `app/` ≈ image contents, `config/` ≈ environment, `state/` ≈ the volume's database + logs; one `.kanbyte/` per project matches one container per project. Docker stays supported and unchanged (the stack-pinning + host-portability requirements are not superseded). Glossary is ADD-ONLY (layout + modes entries); DEPLOYMENT.md gains an in-project section.

#### Scenario: The two deployment shapes coexist

- **WHEN** a project runs kanbyte via Docker and another via the in-project layout
- **THEN** both are valid, documented deployments of the same codebase, and the glossary records the 1:1 mapping without altering the existing entries