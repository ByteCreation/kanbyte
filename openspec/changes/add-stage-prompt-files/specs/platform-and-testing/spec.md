# Spec Delta

## MODIFIED Requirements

### Requirement: Self-contained packaging

A kanbyte release SHALL be packageable from the source repo into a self-contained
`.kanbyte/app/` payload — binary, built frontend assets (`public/`), Inertia
views (`resources/views/`), and the stock stage-prompt files (`prompts/`) — plus
a `VERSION` stamp. The payload SHALL require neither the source repo nor a build
toolchain at runtime (migrations are compiled into the binary).

#### Scenario: A release becomes a vendored app

- **WHEN** a maintainer packages a release
- **THEN** the payload carries everything the binary needs to serve (views and the stock prompts included) with a VERSION stamp, and a project can install it without kanbyte's source tree or a cargo/npm toolchain

#### Scenario: The stock prompts ship as copyable files

- **WHEN** a project installs a packaged release
- **THEN** `.kanbyte/app/prompts/` holds the six stock files — the manual restore-to-default source — available to copy into the project's prompt directory