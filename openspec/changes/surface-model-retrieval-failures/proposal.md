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

### Batch 2 (owner feedback 2026-12-30, verbatim — typos preserved):

> "in settings in agent runtime, when setting up a new project the error "the
> OpenCode server returned no models for the entered project directory — check
> the path (a typo'd or stale directory answers empty); you can still enter a
> model manually Manual entry stays available — type providerID/modelID above.".
> The text "the OpenCode server returned no models for the entered project
> directory" makes no sense. Needs to be general. Change to something like
> "Model list cannot be retrived at this time. Refresh the list to try again or
> check OpenCode API URL is valid.". also, have 1 retry attempt at the point of
> landing on this settings page to save the user a click, and make sure it can't
> go in an infinate error loop."

(typos "retrived"/"infinate" = retrieved/infinite.) TWO requirements:

- **General failure copy.** The discovery warning becomes ONE general message for
  EVERY degradation mode (empty — scoped or unscoped — and unreachable): "The
  model list cannot be retrieved at this time. Refresh the list to try again, or
  check the OpenCode API URL is valid." (the owner's copy, typo-corrected;
  "OpenCode API URL" the registry label). The directory-specific explanation,
  the manual-entry clause (the UI suffixes already carry it — the doubled
  sentence resolves), and the raw error detail (server-log only) drop. The
  settings row + the wizard + the CLI all carry it (the shared backend string).
  The amber error + the fallbacks are UNCHANGED.
- **Bounded automatic retry on landing.** When the settings page's INITIAL model
  retrieval fails, exactly ONE automatic in-place retry fires (at most once per
  page load — the saved click); the retry never retries itself; no periodic or
  cascading re-fetch; the error state is TERMINAL until the user acts (manual
  refresh — explicit and unbounded — URL fix, or manual entry). Settings page
  only; the wizard gets the copy, not the retry.

## Impact

- **Capabilities**: `settings` (THREE ADDED — the original failure-surfacing
  requirement + Batch 2's general copy + bounded retry). ADDED-only — no MODIFIED,
  no contradiction with the existing "Model discovery proxied through kanbyte"
  (this REFINES its "degrade gracefully" with explicit surfacing + retry; the
  graceful fallbacks are PRESERVED, and that requirement's scenarios are
  wizard-centric + untouched). BATCH 2 OVERRIDE FLAG (for the promotion pass):
  that requirement's scenario "An empty listing for the entered dir warns"
  (main spec :146-149, THEN "the UI warns the listing is empty FOR THAT
  DIRECTORY") is SUPERSEDED by the general-copy ruling (the owner's 2026-12-30
  feedback) — ADDED-only stacking holds (no MODIFIED delta; the override is
  recorded in design.md decision 16 + flagged here, the enforce-config
  precedent). The sibling "The server is down — no dead end" (:141-144) SURVIVES.
- **FRONTEND-ONLY for the original requirement** (flagged explicitly): the
  `GET /api/models` endpoint already exists and returns everything needed
  (`{models, default, location, warning}`); the status code rides the fetch
  response. ZERO `src/` Rust, no wire-shape change, E-gate OUT, cargo NOT
  required. **BATCH 2 AMENDS THIS**: the general copy changes the BACKEND warning
  string (`src/infra/opencode/mod.rs` `discover_models` — the three variants
  unify to one; the wire shape is UNCHANGED, `warning` stays `Option<String>`)
  → **cargo APPLIES for Batch 2** (E-gate: test + clippy + fmt), on top of the
  frontend retry work. The Rust pin `tests/api_models.rs:113-116`
  (`warning.contains("project directory")`) UPDATES to the general copy (an
  owner-ruling pin update, NOT a regression — the warning-presence assertion at
  :98 survives); the e2e leg `settings.spec.ts:1498`
  (`toContainText('the OpenCode server is unreachable')`) updates likewise.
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
  scope (the wizard already carries its own warning). **BATCH 2**: the
  `settings.spec.ts:1498` copy assertion UPDATES (owner-ruling pin update); NEW
  additive legs pin the bounded retry (exactly one automatic attempt on landing,
  terminal failure — no loop, manual refresh unbounded, no auto-chain); the
  wizard leg stays visibility-only (untouched).
- **GLOSSARY**: the warning token is already documented (the "Design system" entry);
  no new term (an optional add-only dated note is a builder call, recorded in tasks).
- **Promotion**: stays unpromoted (owner-gated; never unprompted).
- **Standing rules held**: planning-only (openspec artifacts + validation; no app
  code); NOT committed; no live agents; dev :8000 + live_spawn gate untouched;
  scheduler OFF.