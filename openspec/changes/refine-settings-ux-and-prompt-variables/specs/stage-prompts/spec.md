# Spec Delta

## ADDED Requirements

### Requirement: Stage prompt variables

Stage prompts SHALL support three variables: `{ticket_ref}` (the ticket
reference — substituted into the resolved content at delivery), `{todo_id}` (the
runtime todo id — unknown at delivery, delivered literal; the agent fills it at
call time), `{ROLE}` (roster-role naming context — delivered literal). The Stage
prompts settings pane SHALL carry a variables reference listing each variable,
its meaning, and how to include it. Unknown `{tokens}` pass through literal.

#### Scenario: ticket_ref substitutes at delivery

- **WHEN** a stage trigger fires and the resolved prompt (project file or stock) contains `{ticket_ref}`
- **THEN** the delivered prompt carries the real ticket reference in its place — both sources substitute

#### Scenario: Runtime and roster tokens stay literal

- **WHEN** the resolved prompt contains `{todo_id}`, `{ROLE}`, or an unknown `{token}`
- **THEN** they are delivered as-is (`{todo_id}` is filled by the agent at call time; `{ROLE}` is a naming pattern; the unknown token passes through untouched)

#### Scenario: The pane carries the reference

- **WHEN** the Stage prompts pane renders
- **THEN** the variables reference lists all three variables with their meanings, how to include them, and the passthrough rule

#### Scenario: The editors and read paths serve the raw template

- **WHEN** a user reads or edits a prompt (the pane editor or `GET /api/prompts`)
- **THEN** the content shows the raw template (literal `{ticket_ref}`) — substitution is delivery-side only