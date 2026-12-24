# Spec Delta

## MODIFIED Requirements

### Requirement: Versioned immutable artifacts

A ticket SHALL own one artifact per stage (brief, spec, task list, review, test plan, done summary) and these accumulate on the ticket as it advances through its stages. Versions are immutable once written; regeneration appends a new version and never overwrites.

#### Scenario: Artifacts accumulate per stage

- **WHEN** a ticket advances through its stages
- **THEN** each stage's artifact exists on that same ticket and every prior version of each artifact remains readable

#### Scenario: Artifact regenerated

- **WHEN** an artifact is regenerated
- **THEN** a new version is appended and prior versions remain readable

### Requirement: Rework lineage

Todos created when a ticket steps back to Tasks SHALL link to the findings (failed tests, review gaps) that caused the rework.

#### Scenario: Test-fail rework carries findings

- **WHEN** a test failure steps a ticket back to the Tasks stage
- **THEN** the new todos carry lineage to the failed-test findings on that same ticket