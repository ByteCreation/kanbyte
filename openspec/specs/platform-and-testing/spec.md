# platform-and-testing Specification

## Purpose

Pins the stack and engineering practices: Laravel Rust + Inertia React + SQLite in one Docker container per project, trait-first modular design with tests, and a maintained domain glossary.

## Requirements

### Requirement: Stack pinning and packaging

The app SHALL be built on pinned exact versions of the laravel-rust crates with an Inertia React frontend and SQLite, packaged as one standalone Docker container per project, single user with no login (security managed by network access).

#### Scenario: Container per project

- **WHEN** kanbyte is deployed for a project
- **THEN** it runs as a standalone container with its own SQLite volume and no login requirement

### Requirement: Trait-first modular design

Domain contracts SHALL be expressed as traits written first; trait tests SHALL exist before business-logic implementations; modules SHALL be arranged to minimize inter-dependencies.

#### Scenario: Trait tests precede logic

- **WHEN** implementation of a module begins
- **THEN** the trait definition and its tests exist in the repository before the logic implementation

### Requirement: Unit and integration tests

The app SHALL ship unit tests for domain logic and integration tests for API + persistence flows, including the dual-path contract tests required by api-parity.

#### Scenario: Test suites gate merge

- **WHEN** changes are proposed
- **THEN** unit and integration suites pass before merge

### Requirement: WebUI browser test suite

The WebUI SHALL be covered by an automated browser test suite driving the app as served (nginx front, no mocked backend), exercising every card control and board behaviour, and serving as the UI path for the dual-path contract tests required by api-parity.

#### Scenario: Control click-through

- **WHEN** the suite exercises a card control (e.g. the delete-confirm popup, pause/resume icon swap)
- **THEN** the rendered behaviour matches the board-ui spec and the resulting state matches the API-path result

### Requirement: Host portability

The application SHALL NOT depend on any specific host: it SHALL run in any Docker-capable environment, and all host-specific values (listen ports, OpenCode endpoint, herdr binary path, timeouts, data volume paths) SHALL come from environment/config. No hardcoded workstation paths or hosts; the Dockerfile SHALL be architecture-agnostic.

#### Scenario: Deploy to a different host

- **WHEN** the container image runs on another Docker host with its own env config
- **THEN** the application starts and serves without any workstation-specific configuration

#### Scenario: Architecture-agnostic build

- **WHEN** the image is built for a different target architecture
- **THEN** it builds and runs (multi-stage, arch-agnostic Dockerfile)

### Requirement: Maintained domain glossary

A domain glossary SHALL be maintained in the repository and updated in the same change that introduces or renames a domain term, supporting domain-driven design.

#### Scenario: Glossary updated with a rename

- **WHEN** a change renames a domain term
- **THEN** the glossary is updated in the same change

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
