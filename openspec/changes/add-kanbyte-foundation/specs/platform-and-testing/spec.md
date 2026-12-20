# Spec Delta

## Purpose

Pins the stack and engineering practices: Laravel Rust + Inertia React + SQLite in one Docker container per project, trait-first modular design with tests, and a maintained domain glossary.

## ADDED Requirements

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

### Requirement: Maintained domain glossary

A domain glossary SHALL be maintained in the repository and updated in the same change that introduces or renames a domain term, supporting domain-driven design.

#### Scenario: Glossary updated with a rename

- **WHEN** a change renames a domain term
- **THEN** the glossary is updated in the same change