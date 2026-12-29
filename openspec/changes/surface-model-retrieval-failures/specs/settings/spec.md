# Spec Delta

## ADDED Requirements

### Requirement: Model retrieval failure surfacing and retry

When the `GET /api/models` retrieval feeding a settings model dropdown fails or
returns no models, kanbyte SHALL surface it on EACH affected dropdown (the
`opencode_model` picker + stage-prompt selectors): a refresh icon appears beside
it and amber text (the warning-text token) beneath reads "Error: {status-code}.
No models found. Refresh to try again." ({status-code} its HTTP status). The icon
re-fetches in place; success loads models and clears the error. Fallbacks
stay — never a dead end.

#### Scenario: A failed or empty retrieval surfaces the error and refresh

- **WHEN** the settings page's model retrieval fails (a non-ok response or a network error) or returns an empty listing, so no model names load into a dropdown
- **THEN** a refresh icon appears next to that dropdown and amber text beneath it reads "Error: {status-code}. No models found. Refresh to try again." with {status-code} the retrieval response's actual HTTP status

#### Scenario: The refresh icon retries in place

- **WHEN** the user presses the refresh icon next to a model dropdown
- **THEN** kanbyte re-attempts `GET /api/models` (no full-page refresh); on success the dropdown populates with the models and the error text + refresh icon clear, and on continued failure the error persists with the status code reflecting the latest attempt

#### Scenario: The fallbacks never disappear

- **WHEN** the failure surfacing is active on a model dropdown
- **THEN** the graceful-degradation fallbacks stay available — manual `providerID/modelID` entry on the settings row and the "Use default" option on the stage selectors — so the user is never at a dead end (the existing "never a dead end" guarantee holds)