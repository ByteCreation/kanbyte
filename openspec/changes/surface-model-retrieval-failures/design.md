# Design — surface-model-retrieval-failures

## The mechanics (verified against the tree, HEAD `bcbcebe`)

### Where the model dropdowns live (settings page)
- The `opencode_model` settings row's discovered-models picker — `settings-model-picker`
  testid, `Settings.tsx:399-424`.
- Every stage-prompt model selector — `stage-prompt-model-{stage}` testids,
  `Settings.tsx:907-923`.
Both are fed by ONE shared page-level fetch (`Settings.tsx:1228-1244`).

### How the fetch works today
- One-shot on mount: `fetch('/api/models')` → `response.ok ? response.json() : null`
  → `setDiscovery(body)`. A network error is caught silently (`.catch(() => {})`).
- The `discovery` state is `null` until a successful fetch and is NEVER reset, so a
  failed fetch leaves it `null` for the life of the page — the source of the owner's
  "have to refresh the page."

### Today's failure UX (the owner's "silent" complaint)
- **Non-ok response (e.g. 500) OR network error** → `discovery` stays `null`:
  - settings-row picker: `modelPickerOptions` returns `null` → the picker is HIDDEN
    entirely (manual text entry only);
  - stage selectors: `modelChoices` is built with only "Use default" (+ any stale
    current pick);
  - NO status code, NO message, NO retry. The only recovery is a full page refresh.
- **200 + empty `models` + `warning`** → the settings row shows the passive
  `settings-model-warning` text ("{warning} Manual entry stays available…"); the
  stage selectors show NO warning (the warning render is gated to `opencode_model`,
  `Settings.tsx:468`).

### The endpoint contract (`models.rs` + `opencode/mod.rs` `discover_models`)
- `GET /api/models` → `{models, default, location, warning}`. The graceful ladder
  lives in `discover_models`: OpenCode-server unreachable OR empty listing → EMPTY
  list + a `warning` string, returned as HTTP **200** — "never an error"
  (`models.rs:10-11`). Non-200 only on serialization failure (500) or a settings-read
  failure (`opencode_api_url()` / `project_dir()` propagate with `?`).
- **CONSEQUENCE (flagged for the reviewer):** the COMMON failure mode (server
  unreachable / empty) returns **200** with `models: []` + `warning`, so the status
  code shown is then 200 ("Error: 200. No models found."). Hard failures (500) show
  500. The spec pins the owner's literal "{status-code} = the retrieval's actual HTTP
  status." The owner may have expected a non-200; 200 is honest + diagnostic (200 ⇒
  look at the OpenCode server / directory; 5xx ⇒ kanbyte errored). Recorded as an
  open item below.

## Vehicle — a NEW ADDED-only change (not a fold)

The failure UX spans BOTH model dropdowns. No single active change owns both pins:
- `refine-settings-prompts-and-stage-models` owns ONLY the stage-prompt selector (via
  MODIFIED "Stage prompts settings section") — and it is ALREADY implemented
  (`a0a005`), builder-reviewer green-lit, tasks 29/29 checked. Folding would force
  re-implementation + re-review of a landed change.
- The `opencode_model` settings-row picker is owned by the PROMOTED main spec's
  "Model discovery proxied through kanbyte" (add-file-driven-config D8, archived).

A new ADDED-only requirement covers both dropdowns with one coherent pin, contradicts
nothing (the existing "degrade gracefully — never a dead end" guarantee is PRESERVED —
this layers explicit surfacing + retry on top), and keeps ADDED-only stacking.
Precedent: the D9 + save-behaviour rounds folded ONLY because they reversed pins the
host change OWNS; this change adds a NEW concern, so a new dir is the cleaner vehicle.

## Decisions

1. **Trigger = failure OR empty.** The owner's "if no models load" covers both the
   hard-failure modes (non-ok / network error) and the empty-listing mode (200 +
   `models: []`). The surfacing fires on EITHER.
2. **{status-code} = the retrieval's actual HTTP status**, captured from the fetch
   response. Network-error fallback (no status when the fetch throws) is a builder
   decision (open item).
3. **Amber = the design system's warning-text token.** `text-warning-text` (→
   `--color-warning-text` → `--kb-warning-text`: amber-700 light / amber-400 dark,
   `app.css:73/107`). NEVER a hardcoded colour — the "Design system" GLOSSARY entry
   pins the token roles (amber = warning).
4. **Refresh = in-place re-fetch, no page reload.** The refresh icon re-runs the
   `GET /api/models` fetch and updates the `discovery` state in place (the rows
   reflect the models without a `router.reload()`), consistent with §9's in-place
   row updates.
5. **Fallbacks preserved.** Manual entry (settings row) + "Use default" (stage
   selectors) stay available during the surfacing — the "never a dead end" guarantee
   is NOT relaxed.
6. **Scope = the settings page only.** The setup wizard's model panel already carries
   its own warning (`setup-model-warning`, pinned `setup.spec.ts:83`) and is OUT of
   scope — the owner's report is settings-scoped ("settings, model dropdowns").
7. **The passive `settings-model-warning` text.** The new amber error + refresh is the
   PRIMARY failure surfacing. Whether the old passive warning text coexists or is
   subsumed by the amber error is a builder call (recorded) — the owner's amber text
   is what the spec pins.

## Open items (builder-decidable with a recorded decision; none gates the spec)
- The network-error status fallback (no HTTP status when the fetch throws) — builder
  picks the representation (e.g. "Error: --." / "Error: network.").
- Whether the old passive `settings-model-warning` text coexists with or is replaced
  by the amber error — builder records the call.
- The refresh icon's exact glyph + testids (e.g. `settings-model-refresh` /
  `stage-prompt-model-refresh-{stage}`) — builder picks, consistent with the testid
  conventions.
- The "Error: 200" reading for the common (server-unreachable/empty) case — flagged
  for reviewer adjudication; the spec pins the owner's literal "{actual status code}."

## E2E pins to preserve (builder task)
- `settings-model-picker` + `stage-prompt-model-{stage}` testids unchanged.
- The suite's degraded-discovery legs inject at the network edge
  (`page.route('**/api/models', …)`) — the builder adds failure-injection legs (a
  non-ok fulfil + an empty-listing fulfil) to pin the new surfacing + retry.
- The setup wizard's `setup-model-warning` leg is untouched (wizard out of scope).

## Batch 2 — general copy + bounded retry (owner feedback 2026-12-30)

The owner user-tested the Agent runtime pane of settings on :8000 and filed
(verbatim, typos preserved): *"in settings in agent runtime, when setting up a
new project the error "the OpenCode server returned no models for the entered
project directory — check the path (a typo'd or stale directory answers empty);
you can still enter a model manually Manual entry stays available — type
providerID/modelID above.". The text "the OpenCode server returned no models for
the entered project directory" makes no sense. Needs to be general. Change to
something like "Model list cannot be retrived at this time. Refresh the list to
try again or check OpenCode API URL is valid.". also, have 1 retry attempt at
the point of landing on this settings page to save the user a click, and make
sure it can't go in an infinate error loop."* (typos "retrived"/"infinate" =
retrieved/infinite.)

TWO requirements: (1) GENERALIZE the warning copy; (2) ONE bounded automatic
retry on landing. Both ride THIS change (the failure-surfacing concern — the
vehicle call below).

### Batch 2 grounding (verified against the tree, HEAD 8f1e2fc)

- **The owner's quoted error is a TWO-LAYER concat.** The backend ships
  `discovery.warning` (`src/infra/opencode/mod.rs:202-215` — THREE variants:
  (a) empty-for-entered-dir "the OpenCode server returned no models for the
  entered project directory — check the path (a typo'd or stale directory
  answers empty); you can still enter a model manually"; (b) empty-unscoped
  "the OpenCode server returned no models — you can still enter a model
  manually"; (c) unreachable "the OpenCode server is unreachable for model
  discovery — you can still enter a model manually: {error}"). The frontend
  appends its OWN suffix (`Settings.tsx:607`: "{warning} Manual entry stays
  available — type providerID/modelID above.") — hence the owner's quoted
  DOUBLED sentence ("...manually Manual entry stays available..."). The wizard
  (`Setup.tsx:285`) concatenates the same way ("...below."); the CLI
  (`console/setup.rs:62`) prints "discovery: {warning}" raw.
- **The registry label is "OpenCode API URL"** (`src/domain/settings.rs:273`)
  — the owner's "check OpenCode API URL is valid" matches the registry label
  exactly (no label drift to reconcile).
- **The warning's consumers are exactly three**: the settings row
  (`Settings.tsx:605-608`, gated to `opencode_model`), the wizard
  (`Setup.tsx:280-286`), the CLI (`console/setup.rs:61-62`). Generalizing the
  backend string generalizes all three at once; each keeps its own manual-entry
  suffix (the CLI's manual-entry path is the choice-menu sentinel,
  `console/setup.rs:8`).
- **The pins the copy change touches (owner-ruling updates, NOT regressions):**
  (1) RUST — `tests/api_models.rs:113-116` asserts
  `warning.contains("project directory")` ("the warning names the entered dir
  (the typo'd/stale-dir safety net)") — the directory-specific copy is exactly
  what the owner rules OUT; the leg updates to the general copy (the
  warning-presence assertion at :98 survives — the general warning still
  ships); (2) E2E — `settings.spec.ts:1498` asserts the passive warning
  `toContainText('the OpenCode server is unreachable')` — updates to the
  general copy; the setup wizard's `setup.spec.ts:84` leg is VISIBILITY-only
  (survives untouched); (3) MAIN SPEC — "Model discovery proxied through
  kanbyte" scenario "An empty listing for the entered dir warns" (:146-149)
  THENs "the UI warns the listing is empty FOR THAT DIRECTORY" — the owner's
  general-copy ruling OVERRIDES that copy-level pin. ADDED-only stacking holds
  (no MODIFIED delta — the override is recorded HERE + flagged for the
  promotion pass, the enforce-config precedent). The sibling scenario "The
  server is down — no dead end" (:141-144: "the UI says so, offers the server
  default (when readable) and manual entry") SURVIVES — the general copy still
  "says so", the manual-entry suffix still offers entry, and the
  default-if-readable ladder is untouched.
- **The retry mechanics today**: ONE page-level `loadModels` (`Settings.tsx`
  :1467-1497, `useCallback`) fired once by a mount effect (:1500-1502); the
  `modelsRetrying` state already disables the refresh icon mid-flight; the
  amber error fires on all THREE failure modes (non-ok / network / empty
  listing — the decision-1 trigger). The automatic retry rides the SAME
  in-place path (no new fetch mechanism).
- **The dev instance state**: project_dir = KAN-1 (OWNER-set during live
  testing, NOT blank); `live_spawn = true` is seeded — do NOT launch agents/runs
  for this work (copy + retry are UI/proxy-level; spawn-off).

### Batch 2 decisions

8. **Vehicle — AMEND THIS UNPROMOTED DELTA IN PLACE** (the doctrine,
    four-times-established: F1 correction round, cycle-2 fold-in, Batch E,
    Batch F/G). The warning copy IS the failure-surfacing copy (this change's
    concern — decision 7 already governed the passive warning); the bounded
    retry EXTENDS decision 4's in-place retry. The delta is unpromoted (the
    impl landed, the delta is still in openspec/changes/) → amend in place; a
    new stacked change would fragment one feature + leave the main-spec :146-149
    override unflagged in the owning change.
9. **ONE general warning for ALL degradation modes** (not per-mode copy) —
    the owner's "needs to be general" + the desired copy ("check OpenCode API
    URL is valid") covers the unreachable case too; unifying means the backend
    drops the directory/unscoped/unreachable variant split (one string). The
    raw `{error}` detail drops from the UI (it stays in the server log — the
    `tracing::warn!` at mod.rs:212 already records it): the owner ruled the
    copy general; the diagnostic keeps its place (log). Trade-off recorded: a
    client-side reader loses the raw error text (the log has it).
10. **The pinned copy** (the owner's, typo-corrected, minimally polished):
    "The model list cannot be retrieved at this time. Refresh the list to try
    again, or check the OpenCode API URL is valid." — "retrived"→"retrieved";
    "OpenCode API URL" matches the registry label (settings.rs:273) exactly.
    The builder may polish within the owner's intent ("something like"); the
    OBSERVABLE is the general copy (no path/dir talk, no doubling).
11. **The doubled sentence resolves by DROPPING the backend's manual-entry
    clause** — the UI suffixes ("Manual entry stays available — type
    providerID/modelID above." / "...below.") already carry the sign-post
    exactly once (decision 5's fallback guarantee holds — the sign-post is not
    lost, it stops being duplicated). The backend warning carries ONLY the
    general copy.
12. **Retry semantics — RETRY-ON-LANDING (once per page load), NOT
    retry-once-per-failed-fetch.** The owner's words scope it: "1 retry attempt
    AT THE POINT OF LANDING ... to save the user a click" — the saved click is
    the FIRST manual refresh. Per-failed-fetch retry would ALSO auto-chain after
    manual refresh clicks (beyond the owner's intent + muddying the terminal
    state: a manual click's failure auto-retrying would mask a persistently
    broken API with extra load). The pin: the automatic retry fires at most ONCE
    per page load (after the INITIAL mount fetch fails); the retry never retries
    itself; no periodic/cascading re-fetch; after the auto-retry fails the error
    is TERMINAL until the user acts. Manual refresh stays UNBOUNDED (an explicit
    user action is the user's agency, never a "loop"). The trigger = any failure
    mode that sets the error state (non-ok / network / empty — the decision-1
    trigger set). Mechanism (a guard flag inside the mount path vs a one-shot
    effect) = the builder's call; the OBSERVABLE is pinned (exactly one
    automatic attempt, then terminal).
13. **The retry is SETTINGS-PAGE-ONLY** — the owner scoped it ("landing on this
    settings page"); the wizard gets the general copy but NO landing retry
    (the wizard is first-start; a failing fetch there is the user's cue to fix
    the endpoint — the existing warning + manual entry stand).
14. **URL change does NOT auto-refetch (non-goal, recorded)** — saving a fixed
    opencode_api_url does not trigger a re-fetch; the recovery the copy points
    at is the refresh click (which re-reads the settings server-side — the new
    URL takes effect) or a page reload. The owner did not ask for URL-save
    invalidation; out of scope.
15. **The amber error is UNCHANGED** — "Error: {status-code}. No models found.
    Refresh to try again." is the owner's literal pin from the original
    feedback; Batch 2 touches the PASSIVE warning copy only (the owner quoted
    the passive warning, not the amber error). The coexist call (task 2.4)
    holds — the passive warning now reads the general copy alongside the amber
    error.
16. **The main-spec override flag (for the promotion pass)** — main spec
    settings "Model discovery proxied through kanbyte" scenario :146-149
    ("the UI warns the listing is empty FOR THAT DIRECTORY") is superseded by
    the general-copy requirement (the owner's ruling). ADDED-only stacking
    holds; the promotion pass rewrites that scenario's THEN to the general copy
    (the enforce-config "main-spec language flagged for the promotion pass"
    precedent). The sibling :141-144 scenario survives (above).

## Standing rules
- FRONTEND-ONLY (resources/js) — flagged explicitly: NO `src/` required (the endpoint
  exists; the status code rides the response).
- No live agents as test side effects; strays 0/0 before AND after.
- Planning-only until the coordinator briefs the builder (the sequence is gated).