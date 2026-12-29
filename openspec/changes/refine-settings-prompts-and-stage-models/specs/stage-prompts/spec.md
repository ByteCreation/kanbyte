# Spec Delta

## ADDED Requirements

### Requirement: Stage model persistence

Each stage's model SHALL persist in the project's stage prompt file
(`<project_dir>/kanbyte/prompts/<stage>.md`) as a frontmatter `model:` key. Unset
(no frontmatter / blank) falls through to the existing pin chain. Resolution
SHALL strip the frontmatter — the delivered prompt is the content only. The read
paths (`GET /api/prompts`) serve content + model separately; the raw-template
boundary holds (no frontmatter, no substitution). Stock prompts resolve as unset.

#### Scenario: A frontmatter model persists and resolves

- **WHEN** a stage's project file carries a `model: <providerID/modelID>` frontmatter key
- **THEN** the model resolves from the file, the model selector's immediate save writes it, and the pane's selector shows it as selected

#### Scenario: Unset falls through

- **WHEN** a stage's file has no frontmatter (or a blank `model:` key)
- **THEN** the model is unset and the spawn uses the existing pin chain (assigned agent → default_assigned → global Default model → server default)

#### Scenario: Delivery strips the frontmatter

- **WHEN** a stage trigger fires and the project file carries frontmatter
- **THEN** the delivered prompt is the CONTENT only (the frontmatter stripped, `{ticket_ref}` substituted per the variables requirement) — the frontmatter never reaches the agent

#### Scenario: The read path serves content + model

- **WHEN** a user reads a prompt (`GET /api/prompts/{stage}`)
- **THEN** the response carries the content (no frontmatter) + the model separately; the raw template is unchanged (no variable substitution)