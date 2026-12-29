# Tasks — surface-model-retrieval-failures

FRONTEND-ONLY (resources/js) — the `GET /api/models` endpoint exists; ZERO `src/`
Rust, E-gate OUT, cargo NOT required. Standing rules throughout: no live agents as a
test side effect (Playwright spawn-off); strays 0/0 before AND after every run; keep
the existing e2e pins (task 3.2). Planning-only until the coordinator briefs the
builder.

## 1. Capture the retrieval outcome + a retry

- [ ] 1.1 Rework the page-level `GET /api/models` fetch (`Settings.tsx:1228-1244`) to
  capture the response's HTTP status and distinguish the outcome: (a) success with
  models, (b) empty listing, (c) hard failure (non-ok / network error) + the status
  code. Expose a retry function that re-runs the fetch and updates the `discovery`
  state IN PLACE (no `router.reload()`).
- [ ] 1.2 Record the network-error status fallback (no HTTP status when the fetch
  throws) — a builder decision (e.g. "Error: --." / "Error: network."), consistent
  with the amber error template.

## 2. The failure surfacing UI

- [ ] 2.1 Settings-row picker (`opencode_model`): on failure/empty, render a REFRESH
  ICON next to the `settings-model-picker` + amber text beneath it — "Error:
  {status-code}. No models found. Refresh to try again." ({status-code} the
  retrieval's actual status) — using the `text-warning-text` token (NEVER a hardcoded
  colour). The refresh icon fires the retry (in place).
- [ ] 2.2 Stage-prompt selectors: the SAME surfacing (amber text + refresh icon +
  in-place retry) next to each `stage-prompt-model-{stage}` selector — today these
  show NO warning on failure; this adds it.
- [ ] 2.3 On a successful retry, clear the error text + refresh icon and populate the
  dropdown with the models (in place).
- [ ] 2.4 PRESERVE the graceful fallbacks: manual entry (settings row) + "Use
  default" (stage selectors) stay available during the surfacing (never a dead end).
  Record whether the old passive `settings-model-warning` text coexists with or is
  replaced by the amber error.

## 3. Tests + verification

- [ ] 3.1 E2E: add failure-injection legs (the suite's `page.route('**/api/models')`
  family): a non-ok fulfil (e.g. 500) + an empty-listing fulfil (200, `models: []`) —
  pin the refresh icon + amber error text (with the status code) on BOTH the
  settings-row picker AND a stage selector; pin the retry (a second fulfil carrying
  models → the dropdown populates + the error clears).
- [ ] 3.2 Preserve the existing pins: `settings-model-picker`,
  `stage-prompt-model-{stage}`, the long-name truncation leg, the setup wizard's
  `setup-model-warning` leg (untouched).
- [ ] 3.3 `npm run types:check` + `npm run check` green; the Playwright settings suite
  green; strays 0/0 ×2; NO live agents.
- [ ] 3.4 GLOSSARY: no new term (the warning token is already in the "Design system"
  entry); optional add-only dated note recording the failure-surfacing UX (builder
  call).