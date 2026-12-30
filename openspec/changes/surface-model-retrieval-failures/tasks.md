# Tasks — surface-model-retrieval-failures

FRONTEND-ONLY (resources/js) — the `GET /api/models` endpoint exists; ZERO `src/`
Rust, E-gate OUT, cargo NOT required. **BATCH 2 (§4) AMENDS THIS**: the general
copy changes the backend warning string (`src/infra/opencode/mod.rs`) → cargo
APPLIES for §4 (the wire shape is unchanged). Standing rules throughout: no live
agents as a test side effect (Playwright spawn-off); strays 0/0 before AND after
every run; keep the existing e2e pins (task 3.2). Planning-only until the
coordinator briefs the builder.

## 1. Capture the retrieval outcome + a retry

- [x] 1.1 Rework the page-level `GET /api/models` fetch (`Settings.tsx:1228-1244`) to
  capture the response's HTTP status and distinguish the outcome: (a) success with
  models, (b) empty listing, (c) hard failure (non-ok / network error) + the status
  code. Expose a retry function that re-runs the fetch and updates the `discovery`
  state IN PLACE (no `router.reload()`).
- [x] 1.2 Record the network-error status fallback (no HTTP status when the fetch
  throws) — a builder decision (e.g. "Error: --." / "Error: network."), consistent
  with the amber error template.

## 2. The failure surfacing UI

- [x] 2.1 Settings-row picker (`opencode_model`): on failure/empty, render a REFRESH
  ICON next to the `settings-model-picker` + amber text beneath it — "Error:
  {status-code}. No models found. Refresh to try again." ({status-code} the
  retrieval's actual status) — using the `text-warning-text` token (NEVER a hardcoded
  colour). The refresh icon fires the retry (in place).
- [x] 2.2 Stage-prompt selectors: the SAME surfacing (amber text + refresh icon +
  in-place retry) next to each `stage-prompt-model-{stage}` selector — today these
  show NO warning on failure; this adds it.
- [x] 2.3 On a successful retry, clear the error text + refresh icon and populate the
  dropdown with the models (in place).
- [x] 2.4 PRESERVE the graceful fallbacks: manual entry (settings row) + "Use
  default" (stage selectors) stay available during the surfacing (never a dead end).
  Record whether the old passive `settings-model-warning` text coexists with or is
  replaced by the amber error.

## 3. Tests + verification

- [x] 3.1 E2E: add failure-injection legs (the suite's `page.route('**/api/models')`
  family): a non-ok fulfil (e.g. 500) + an empty-listing fulfil (200, `models: []`) —
  pin the refresh icon + amber error text (with the status code) on BOTH the
  settings-row picker AND a stage selector; pin the retry (a second fulfil carrying
  models → the dropdown populates + the error clears).
- [x] 3.2 Preserve the existing pins: `settings-model-picker`,
  `stage-prompt-model-{stage}`, the long-name truncation leg, the setup wizard's
  `setup-model-warning` leg (untouched).
- [x] 3.3 `npm run types:check` + `npm run check` green; the Playwright settings suite
  green; strays 0/0 ×2; NO live agents.
- [x] 3.4 GLOSSARY: no new term (the warning token is already in the "Design system"
  entry); optional add-only dated note recording the failure-surfacing UX (builder
  call).

## 4. Batch 2 — general copy + bounded retry (follow-up build; owner feedback 2026-12-30)

Owner feedback (design.md §Batch 2): (1) the warning copy must be GENERAL (the
owner's quoted text "makes no sense"; the doubled sentence must go); (2) ONE
bounded automatic retry on landing — "can't go in an infinate error loop."
design.md decisions 8-16. CAUTION: `live_spawn = true` is seeded — do NOT launch
agents/runs (copy + retry are UI/proxy-level; spawn-off).

- [x] 4.1 **Unify the backend warning to ONE general string** —
  `src/infra/opencode/mod.rs` `discover_models` (:202-215): the three variants
  (empty-for-entered-dir / empty-unscoped / unreachable-with-raw-error) become
  ONE: "The model list cannot be retrieved at this time. Refresh the list to try
  again, or check the OpenCode API URL is valid." (design.md decision 10 — the
  owner's copy, typo-corrected; builder may polish within intent). DROP the
  manual-entry clause (the UI suffixes carry it — decision 11) + the raw `{error}`
  detail (the `tracing::warn!` at :212 already logs it — decision 9). The wire
  shape is UNCHANGED (`warning` stays `Option<String>`; None on success).
- [x] 4.2 **Verify the three consumers carry the general copy without doubling** —
  the settings row (`Settings.tsx:605-608`: "{warning} Manual entry stays
  available — type providerID/modelID above."), the wizard (`Setup.tsx:280-286`:
  "...below."), the CLI (`console/setup.rs:61-62`: "discovery: {warning}" — the
  choice-menu sentinel already offers manual entry, :8; the builder may adapt the
  CLI phrasing within the general intent). The doubled sentence is GONE (the
  backend no longer ends with "you can still enter a model manually").
- [x] 4.3 **The bounded landing retry** — `Settings.tsx`: when the INITIAL mount
  fetch (`loadModels`, :1467-1497; the mount effect :1500-1502) fails (any error-state mode: non-ok / network /
  empty), fire EXACTLY ONE automatic in-place retry (the same `loadModels` path;
  `modelsRetrying` covers the flight). The retry NEVER retries itself; no periodic
  or cascading re-fetch; after the auto-retry fails the error is TERMINAL until the
  user acts. Manual refresh stays unbounded (explicit user action). Mechanism (a
  guard flag vs a one-shot effect) = the builder's call; the OBSERVABLE is pinned
  (design.md decision 12: at most one automatic attempt per page load).
- [x] 4.4 **Pin updates (owner-ruling, NOT regressions)** —
  `tests/api_models.rs:113-116`: the `warning.contains("project directory")`
  assertion UPDATES to the general copy (the warning-presence assertion at :98
  survives); `e2e/settings.spec.ts:1498`: the `toContainText('the OpenCode server
  is unreachable')` assertion UPDATES to the general copy. The setup wizard's
  `setup.spec.ts:84` leg is visibility-only — UNTOUCHED.
- [x] 4.5 **Batch 2 e2e legs** (additive; spawn-off; strays 0/0): (a) the landing
  retry — inject a failing `page.route('**/api/models')` fulfil + count requests:
  mount → initial fetch + EXACTLY ONE automatic retry (2 requests), no third;
  (b) terminal failure — both fail → the amber error + refresh icon stand, NO
  further automatic requests (the no-loop guarantee); (c) recovery via auto-retry
  — first fulfil fails, auto-retry succeeds → the dropdowns populate + the error
  clears; (d) manual refresh — after the terminal error, one click = one re-fetch
  (no auto-chain); (e) the general copy — the passive warning reads it on the
  settings row (no directory talk, no doubling).
- [x] 4.6 Gates — **cargo APPLIES** (§4.1 touches src/: E-gate test + clippy + fmt
  green — the amended claim); `npm run types:check` + `npm run check` +
  `npm run build` clean (build before Playwright); Playwright spawn-off green (the
  updated + new legs, no regression); strays 0/0 before AND after; `openspec
  validate --all --strict` green; GLOSSARY add-only (no new term expected — an
  optional dated note is a builder call); never promote unprompted.