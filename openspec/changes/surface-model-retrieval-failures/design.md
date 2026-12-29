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

## Standing rules
- FRONTEND-ONLY (resources/js) — flagged explicitly: NO `src/` required (the endpoint
  exists; the status code rides the response).
- No live agents as test side effects; strays 0/0 before AND after.
- Planning-only until the coordinator briefs the builder (the sequence is gated).