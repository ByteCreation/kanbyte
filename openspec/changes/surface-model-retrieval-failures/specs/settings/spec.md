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

### Requirement: General model-retrieval failure copy

The model-retrieval warning SHALL be ONE general message for EVERY degradation mode (empty listing or unreachable server): "The model list cannot be retrieved at this time. Refresh the list to try again, or check the OpenCode API URL is valid." (the owner's copy, typo-corrected). The directory-specific explanation, the manual-entry clause (the UI suffixes carry it), and the raw error detail (server-log only) DROP. The amber error + fallbacks are unchanged.

#### Scenario: Every degradation mode carries the one general warning

- **WHEN** the retrieval degrades in ANY mode (empty listing for the entered directory, empty unscoped listing, or the OpenCode server unreachable)
- **THEN** the passive warning reads the general copy — no directory-specific explanation, no doubled manual-entry sentence (the UI suffix carries it exactly once) — and the raw upstream error detail appears in the SERVER LOG (the tracing warn), not the UI

#### Scenario: The wizard and the console carry the same general copy

- **WHEN** the setup wizard (or the CLI setup) renders the discovery warning
- **THEN** it shows the SAME general copy plus its own manual-entry suffix (no doubling — the shared backend string is what the owner's feedback generalizes); the wizard's scope is otherwise UNCHANGED (copy only — no landing retry in the wizard)

#### Scenario: The amber error and the fallbacks are unchanged

- **WHEN** the failure surfacing is active
- **THEN** the amber "Error: {status-code}. No models found. Refresh to try again." + the refresh icon + the manual-entry / "Use default" fallbacks stay EXACTLY as pinned (the copy amendment touches the passive warning only — never a dead end holds)

### Requirement: Bounded automatic retry on landing

When the settings page's INITIAL model retrieval fails (non-ok response, network error, or empty listing), kanbyte SHALL fire exactly ONE automatic retry in place — at most once per page load, to save the user the refresh click. The retry NEVER retries itself; there is no periodic or cascading re-fetch; the error state is TERMINAL until the user acts (a manual refresh — explicit and unbounded — a URL fix, or manual entry). Settings page only; the wizard gets the general copy, not the retry.

#### Scenario: The landing retry fires exactly once

- **WHEN** the settings page mounts and the initial `GET /api/models` retrieval fails
- **THEN** kanbyte automatically re-attempts the retrieval IN PLACE (no page reload) exactly once, without user action — the saved click

#### Scenario: A failed retry is terminal — no loop

- **WHEN** the automatic retry also fails
- **THEN** the error state is TERMINAL: no further automatic attempts (the retry never retries itself; no periodic or cascading re-fetch); the amber error + the refresh icon stand until the user acts (manual refresh, URL fix, or manual entry)

#### Scenario: A successful retry clears the error

- **WHEN** the automatic retry succeeds
- **THEN** the models load into the dropdowns and the error + the refresh surfacing clear (the same success path as a manual retry)

#### Scenario: Manual refresh stays unbounded; the wizard is excluded

- **WHEN** the user presses the refresh icon after the terminal error
- **THEN** each click re-fetches once (an explicit user action, never an auto-chain — the user's agency, not a loop); the setup wizard gets the general copy but NO landing retry (the owner scoped the retry to the settings page)