# Proposal — surface-model-retrieval-failures

## Why

The owner user-tested dev :8000 on 2026-12-29 and filed: *"settings, model
dropdowns, sometimes model names don't load and have to refresh the page to get
them back. if no models load have a refresh icon appear next to the model dropdown
and under the model dropdown the text in amber 'Error: {status-code}. No models
found. Refresh to try again.' and have {status-code} be the status code for the
model retrieval. when refresh button is pressed the available models are attempted
to be retrieved again."*

Today the failure is SILENT. The settings page fetches the model listing ONCE on
mount (`GET /api/models`, `Settings.tsx:1228-1244`). On a non-ok response or a
network error the `discovery` state stays `null` for the life of the page: the
`opencode_model` row's picker is HIDDEN entirely (manual entry only) and every
stage-prompt selector collapses to "Use default" — no status code, no message, no
retry. The ONLY recovery is a full page refresh (which re-runs the one-shot fetch)
— exactly the owner's "have to refresh the page to get them back." (The
200-with-empty-listing case shows the passive `discovery.warning` text on the
settings row ONLY; the stage selectors show no warning at all.)

## What Changes

- **Refresh icon on failure/empty.** When the model retrieval fails or returns no
  models, a refresh icon appears next to EACH affected dropdown (the settings-row
  picker + every stage-prompt selector).
- **Amber error text with the status code.** Beneath the dropdown, amber text (the
  design system's warning-text token — `text-warning-text`, never a hardcoded
  colour) reads "Error: {status-code}. No models found. Refresh to try again." with
  {status-code} the retrieval's actual HTTP status.
- **In-place retry.** Pressing the refresh icon re-attempts `GET /api/models` — no
  full-page refresh. On success the models populate + the error/icon clear.
- **Fallbacks preserved.** Manual entry (settings row) + "Use default" (stage
  selectors) stay available — the existing "never a dead end" guarantee holds.

## Impact

- **Capabilities**: `settings` (1 ADDED). ADDED-only — no MODIFIED, no contradiction
  with the existing "Model discovery proxied through kanbyte" (this REFINES its
  "degrade gracefully" with explicit surfacing + retry; the graceful fallbacks are
  PRESERVED, and that requirement's scenarios are wizard-centric + untouched).
- **FRONTEND-ONLY** (flagged explicitly): the `GET /api/models` endpoint already
  exists and returns everything needed (`{models, default, location, warning}`);
  the status code rides the fetch response. ZERO `src/` Rust, no wire-shape change,
  E-gate OUT, cargo NOT required.
- **Vehicle**: a NEW ADDED-only change (NOT a fold). The failure UX spans BOTH model
  dropdowns; no single active change owns both pins — `refine-settings-prompts-and-
  stage-models` owns only the stage selector AND is already implemented (`a0a005`) +
  builder-reviewer green-lit + 29/29 tasks (folding would force rework of a landed
  change); the settings-row picker is owned by the PROMOTED main spec. ADDED-only
  stacking is preserved.
- **E2E pins preserved**: `settings-model-picker` + `stage-prompt-model-{stage}`
  testids unchanged; the suite's degraded-discovery legs inject at the network edge
  (`page.route('**/api/models')`) — the builder adds failure-injection legs for the
  new surfacing + retry. The setup wizard's `setup-model-warning` leg is OUT of
  scope (the wizard already carries its own warning).
- **GLOSSARY**: the warning token is already documented (the "Design system" entry);
  no new term (an optional add-only dated note is a builder call, recorded in tasks).
- **Promotion**: stays unpromoted (owner-gated; never unprompted).
- **Standing rules held**: planning-only (openspec artifacts + validation; no app
  code); NOT committed; no live agents; dev :8000 + live_spawn gate untouched;
  scheduler OFF.