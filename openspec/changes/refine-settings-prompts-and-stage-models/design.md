# Design — refine-settings-prompts-and-stage-models

Owner user-test feedback batch (2026-12-27, post `1c72178`), five items, one
change. This design covers each item's system, the resolved forks (F1–F6) with
recommendations + reasoning for reviewer adjudication, the E-gate surface, and
the spawn-chain threading. Grounded against the landed tree (HEAD `1c72178`;
add-stage-prompt-files `ea03d4a`; refine package `686aa90`).

## Item 1 — "OpenCode model" → "Default model" (display rename)

- **Single display site**: `src/domain/settings.rs` `label()` —
  `Self::OpencodeModel => "OpenCode model"` (L251). The registry is data-driven
  (the settings page renders labels from it), so this is the one site.
- **The KEY stays `opencode_model`** (`as_str()`, L190): renaming it would break
  committed `kanbyte.env` files + the D8 discovery wiring + the registry/tests.
  Display-only rename.
- **Description line for consistency**: `description()` (L274-276) currently
  reads "The model freshly spawned sessions run on — providerID/modelID. Unset
  falls back to the OpenCode server's own default." With per-stage models (item
  2), the global becomes the FALLBACK below the stage model — the description
  should reflect that ("the default model stages use when no stage model is
  selected; unset falls back to the OpenCode server's own default"). Builder
  task; display text only.
- **Semantic fit**: with per-stage models, "Default model" is exactly what the
  global `opencode_model` becomes — the fallback when a stage selects nothing.
- **No spec/GLOSSARY pin**: sweep verified — no `openspec/specs/` or GLOSSARY
  occurrence of the exact label "OpenCode model". The settings spec's "Model
  discovery proxied through kanbyte" requirement references the KEY
  (`opencode_model`), not the label — unchanged. Task-level, no spec delta.
- **Do NOT touch** `src/config/services.rs:85` ("OpenCode models" — the
  high-thinking sense, a DIFFERENT meaning; the coordinator flagged it).

## Item 2 — per-stage model selector + spawn integration (THE feature)

### The model-pin chain today (D3, add-agent-registry)

`ticket's ASSIGNED agent's pin → agent.default_assigned's pin → global
opencode_model → server default (None)`. The front tiers are fail-soft (a lookup
failure warns + falls through); the global tier propagates errors. Spec source:
agent-integration "Ticket agent assignment" (main L121).

### The three resolution sites — STAGE IS NOT IN SCOPE at any (verified)

- `build_adapters` (`live_spawn.rs:378-390`) — args: settings + audit_ref (ticket
  ref); chain `assigned_agent_pin → opencode_model`.
- `resolve_model_pin` (`live_spawn.rs:671`) — arg: ticket_ref; doc: "try_spawn
  AND the Done-close archival both build their adapter from it"; chain
  `assigned_agent_pin → opencode_model`.
- `archive_ticket_owning_sessions` (`live_spawn.rs:829-856`) — Done-close
  archival; args: ticket_reference + actor; carries the resolved pin like the
  spawn's; chain `assigned_agent_pin → opencode_model`.

**The lane must THREAD THE STAGE into model resolution** — a `stage` parameter on
these functions (the spawn path knows the stage it is triggering; the Done-close
archival passes the **Done** stage). Map every site; the parity/chain tests drive
`resolve_model_pin` directly — they gain the new tier.

### Precedence — the stage model is the TOP tier (F2, flagged for reviewer)

The owner's wording is ABSOLUTE: "If a model is selected, this is used for the
agent that is spawned as per that stage." Reading: the per-stage model is the
TOP tier —

> **stage's selected model (if any) → assigned agent's pin →
> agent.default_assigned's pin → global `opencode_model` (Default model) →
> server default (None).**

**FLAGGED JUDGMENT CALL (reviewer adjudicates):** the agent-pin interaction — a
stage model OVERRIDING an assigned agent's own pin. The owner's absolute wording
supports top-tier; the counter-argument is that an assigned agent's pin is a
deliberate per-agent choice that a stage-level setting would silently override.
RECOMMENDATION: top tier per the owner's wording (his words are the authority);
the design records the interaction explicitly so the reviewer can rule otherwise
(a softer "stage model after the agent pin" reading would make the stage model a
tier between the assigned pin and `default_assigned`).

### Model options source — reuse the D8 discovery

`GET /api/models` (add-file-driven-config D8; `src/http/handlers/models.rs`;
route `src/routes/api.rs:189`; `settings:read` scope) →
`{models, default, location, warning}`. The `opencode_model` row's
discovered-models picker already consumes it (Settings.tsx — a PAGE-LEVEL fetch
at L1057, `ModelDiscovery` state, the graceful ladder; `SettingDraft`'s
`modelPickerOptions` L309-324 builds the options, the pick writes
`providerID/modelID`). The per-stage selector REUSES the SAME page-level fetch
(shared state — no second fetch). The pick writes `providerID/modelID` (the pin
format the registry validates).

### The UNSET option

The selector needs an UNSET / "Use default" option so a stage with no selection
follows the existing chain (fall-through). Shape: the select's options =
["" (Use default / fall-through), ...discovered models]; the empty value = unset
(no frontmatter `model:` / blank). An unset stage resolves through the chain
exactly as today. (The registry row's UNSET pattern — a disabled "unset"
placeholder — is the precedent, but here unset is a WRITABLE state: selecting it
clears the frontmatter key, unlike the registry where clearing goes through Clear
override.)

### Where the selector lives + save mechanics

The Prompts pane (renamed — item 4) — six stage rows (brief/spec/tasks/review/
test/done), each already carrying a source badge + markdown editor + Restore
(behind confirm) + the variables reference + the sticky save bar (all landed in
`1c72178`). The model select JOINS EACH STAGE ROW as a new draft dimension:

- Drafts: the page-level `promptDrafts: Record<string, string>` (content) gains
  a parallel model dimension (e.g. `modelDrafts: Record<string, string | null>`);
  a stage is "changed" if EITHER its content OR its model draft differs.
- Save: the sticky bar's `savePrompts` extends — ONE `PUT /api/prompts/{stage}`
  per changed stage, the body now `{content, model}` (model null = unset). NO
  `config_changed` (file-based — the project's git history is the version log;
  the cargo side pins that prompt writes emit no events). Partial failure: the
  successful saves stand; the failed stage toasts + its draft stays.
- Reload-after-write + shared toast + thin-client props + deep-link "selection
  survives a save": unchanged.

### The wire-shape change (E-gate — IN SCOPE)

`prompt_json` (`src/http/handlers/prompts.rs:45-51`) returns
`{stage, content, source}` — shared by `GET /api/prompts` (index),
`GET /api/prompts/{stage}` (show), the PUT/restore RESPONSES, AND the settings
page's `stage_prompts` prop. It GAINS `model` (the resolved stage model — from
frontmatter, null when unset). The `UpdatePrompt` input (L69-73, `{content}`)
gains an optional `model: Option<String>` (null/absent = unset/clear). This is
an HTTP SURFACE CHANGE → the E-gate (parity-matrix.md + AGENT_API.md
same-change; `parity_matrix_coverage.rs` verified — NO new route, so the route
tally is unchanged; the matrix row TEXT updates to describe the model field).

## Item 3 — md-file persistence (F1 — reviewer adjudicates)

### The principle + the established pattern

The owner cites the prompts system: `<project_dir>/kanbyte/prompts/<stage>.md`
(`stage_prompts.rs:88-96`), committed to ANY project, embedded stock fallback
(`include_str!` of the repo's `prompts/*.md`), project-file-non-blank → source
`project` else `default`; uncached, read per use; NO `config_changed` (the
project's git history IS the version log); editable in the settings UI + Restore
default. NOTE: the project prompt path is `<project_dir>/kanbyte/prompts/` —
NOT `.kanbyte/` (the `.kanbyte/` convention is the in-project-mode vendored
deployment; `.kanbyte/app/prompts/` is the restore payload).

### The fork

| Form | What | Pros | Costs |
|---|---|---|---|
| **(A) RECOMMENDED — frontmatter** | A YAML `model:` key in each `<project_dir>/kanbyte/prompts/<stage>.md` | Self-contained per stage (one file = the stage's prompt + its model); "md files" plural fits; extends the EXACT pattern the owner cites; NO new route (E-gate churn minimized); the pane already edits these files (the selector is a structured field on the row) | The DELIVERY path must STRIP frontmatter (delivered prompt = content only) — interacts with the {ticket_ref} substitution + the raw-template boundary (resolved below); frontmatter editing in a textarea is awkward (the pane manages it as a STRUCTURED field, not free-text); a blank/no-frontmatter file = unset = fall-through (graceful) |
| **(B) defensible — dedicated settings md** | A `<project_dir>/kanbyte/settings.md` with a stage-models section | Clean separation (settings are settings, prompts are prompts); literally "settings in md files"; extensible to future file-backed settings; Restore (prompt files) naturally untouched by the model | A NEW parse convention (markdown-as-config — keep it minimal + deterministic); possibly a new pane/section (or extend the Prompts pane); a new endpoint family OR extending prompts to read a different file; one more file convention |
| **(C) OUT — kanbyte.env keys** | e.g. `STAGE_MODEL_BRIEF=...` | The established file tier (committed, no secrets) | NOT md — contradicts the owner's EXPLICIT form ("settings need to be in md files"). Recorded for consideration; ruled out by the owner's wording. |

**RECOMMENDATION: (A) frontmatter.** Most literally the pattern the owner cites;
per-stage self-contained; "files" plural (the six stage files); the E-gate churn
is minimized (no new route — the model rides the existing prompts endpoints).
The reviewer adjudicates; if (B) is preferred, the "Stage model persistence"
requirement MOVES to the settings capability + a settings.md parse convention +
the endpoint design changes (recorded so the swap is mechanical).

### Frontmatter mechanics (F1-A)

- **Resolve**: `stage_prompts::resolve` parses the project file's frontmatter →
  `ResolvedStagePrompt { content, source, model }` (content = the body WITHOUT
  frontmatter; model = the `model:` value or None). Stock prompts (no
  frontmatter) → model None.
- **Delivery strips frontmatter**: `deliver_stage_prompt` delivers the CONTENT
  only (frontmatter never reaches the agent). This composes with the landed
  {ticket_ref} substitution (content-only, then substituted).
- **The raw-template boundary HOLDS**: `GET /api/prompts` serves `content` (the
  body, NO frontmatter) + `model` separately. The cargo-pinned "raw template"
  boundary (the existing test writes a file WITHOUT frontmatter → served as-is)
  is UNCHANGED; the refinement is "raw = content without frontmatter, no
  substitution." The variables requirement's scenario stays true.
- **Write**: `write_project_prompt` writes content + the frontmatter block (when
  a model is set). The pane's model select is a STRUCTURED field (not free-text
  in the textarea) — the textarea edits content; the select edits the model.
- **Unset = fall-through**: no frontmatter / blank `model:` → model None → the
  spawn uses the existing chain. Graceful.

### The Restore sub-decision (F3 — flagged for reviewer)

`write_project_prompt` (`stage_prompts.rs:123`) overwrites the WHOLE file, and
`restore_default` (`handlers/prompts.rs:112`) writes `stock_prompt(stage)` via
it — so **Restore-as-written WIPES frontmatter** (the model selection). Two
options:

- **(i) RECOMMENDED — content-only restore (model preserved).** Restore writes
  the stock CONTENT but PRESERVES the frontmatter (the model selection). Rationale:
  Restore default is about the PROMPT (the thing labelled "Restore default
  [prompt]"); the model is an orthogonal SETTING — restoring the prompt should
  not silently clear the user's model choice. The confirmation dialog copy
  becomes accurate: "the prompt CONTENT will be overwritten with stock; your
  model selection is preserved" (the owner's doctrine: state what IS destroyed —
  the content; the model is not). This requires MODIFIED "Destructive actions
  require confirmation" (the Restore scenario) + the section requirement's
  Restore scenario.
- **(ii) full wipe (simpler, worse UX).** Restore writes stock (no frontmatter)
  → the model resets to unset. The confirmation copy stays accurate as-is
  ("overwritten with stock"). Simpler (no confirmation MODIFIED), but destroys
  the user's model selection — surprising for a "Restore default [prompt]" act.

**RECOMMENDATION: (i) content-only restore.** Flagged for reviewer; if (ii) is
preferred, the confirmation MODIFIED drops (simpler delta).

## Item 4 — "Stage prompts" → "Prompts" (rename)

### Display sites

`STAGE_PROMPTS_SECTION = 'Stage prompts'` (`Settings.tsx:751` — the dedicated
section's nav name, rendered before Developer per the Developer-last invariant)
+ the pane heading `<h2>Stage prompts</h2>` (L887). The nav is data-driven from
registry groups + the dedicated section (L1004-1020).

### The spec-side decision (F4 — flagged for reviewer)

The requirement "Stage prompts settings section" lives in add-stage-prompt-files'
settings delta (ADDED, unpromoted) + refine's settings delta (MODIFIED,
unpromoted, `686aa90`). openspec HAS a RENAMED operation (`## RENAMED
Requirements` — verified in the parser). DECISION:

- **RECOMMENDED — keep the requirement identifier, change the DISPLAY label via
  MODIFIED text** (the coordinator's step-5 framing: "Prompts-section rename" as
  a MODIFIED). The requirement name "Stage prompts settings section" is a stable
  internal identifier; its TEXT states the section displays as "Prompts" (nav +
  heading). Rationale: avoids the RENAMED-against-unpromoted syntax/validate
  risk + the stacking churn; the capability `stage-prompts` STAYS regardless;
  the domain term "stage prompt" remains accurate (GLOSSARY). The display rename
  is captured authoritatively in the requirement text.
- Alternative — RENAMED "Stage prompts settings section" → "Prompts settings
  section": the honest identity change, but heavier (RENAMED syntax against an
  unpromoted requirement; future changes reference the new name). Flagged.

### What stays

- **Capability name `stage-prompts` STAYS** (renaming a capability is a much
  bigger deal — stacked deltas + promotion order).
- **Testids** (`settings-pane-stage-prompts`, `stage-prompts-list`) — INTERNAL,
  minimal churn; KEEP (my call — Playwright specs reference them; renaming buys
  nothing user-facing). Recorded.
- **Landed deltas are NOT rewritten** (standing rule) — the refine package's
  design/prose mentions "Stage prompts"; the NEW change's deltas carry the rename
  forward.

### Sweep (verified)

- `openspec/specs/agent-integration/spec.md` "Versioned stage prompts" (L50) —
  a DB-versioning requirement that add-stage-prompt-files **REMOVES** (its
  agent-integration delta has `## REMOVED Requirements → Versioned stage
  prompts`). Handled by the predecessor — NOT this change's concern. (The
  coordinator's note confirmed.)
- GLOSSARY: no "Stage prompts" SECTION entry; the "Stage prompt" entry (L60)
  references "the Settings Stage prompts section" — that reference goes stale
  with the rename. Handled ADD-only (below).
- "OpenCode model" — no GLOSSARY/spec occurrence (item 1 — nothing to fix).

## Item 5 — the Live indicator in the settings header

### The referent (evidence-backed)

"the Live part" = the board's LIVE INDICATOR (`Board.tsx:119-129`): the SSE
connection-state span — green dot + "Live" / amber + "Reconnecting…", title
"Live event stream connected" / "Event stream reconnecting…", driven by
`useEventStream` (`resources/js/hooks/useEventStream.ts` → `{connected}`).
"its normal place" = the board header's PINNED order: "brand → Live → New Brief
→ tag filter on the left; theme + gear right-aligned" (`Board.tsx:110-114`
comment; pinned by reorder-board-header / board-ui). The settings header MIRRORS
the board header (KanByte brand + Settings label left, theme + X right — post
`1c72178`) but carries NO Live indicator.

**ADD not restore**: `git log -S "Live" -- Settings.tsx` is EMPTY — the settings
page NEVER had a Live element. The owner's mental model: the settings header IS
the board-header family, so the Live indicator belongs there "in its normal
place" (right after the brand, matching the board's pinned order). Ruled out: the
`live_spawn` toggle (registry "Developer" group) — it ALREADY has a visible
normal place (Settings → Developer; Setup.tsx references it), so "needs to be
visible in its normal place" doesn't fit it.

### The mechanism (F5)

The settings page needs the SSE connection state. `useEventStream` is board-only
today but is a reusable HOOK. Options:

- **RECOMMENDED — the settings page subscribes its OWN event stream** via the
  existing `useEventStream` hook (a second SSE client). VERIFY the endpoint
  (`GET /api/events/stream`) tolerates multiple concurrent clients + no
  per-connection side effects: the stream is a READ-ONLY replay (the server
  pushes `update` frames per event-log row; EventSource native reconnect with
  `Last-Event-ID`; the `</stream>` sentinel ends it). Concurrent clients are
  standard (each EventSource is independent; the server replays after the cursor)
  — but the lane verifies no per-connection state/mutation.
- Alternative — a shared state mechanism (a context/store across pages). Heavier;
  the settings page is a separate Inertia page (no shared React tree with the
  board), so a shared mechanism would need a provider above both — more churn
  than a second hook subscription.

The indicator renders in the settings header IMMEDIATELY AFTER the KanByte brand
(the board's brand → Live adjacency), matching the pinned order. The board
header's pinned order + behavior must NOT regress (the settings indicator is
additive). Playwright pin: the indicator's presence + state on the settings page.

**No E-gate impact**: the settings page CONSUMES the existing `GET /api/events/
stream` endpoint — no new endpoint/scope/event. (The endpoint already exists;
multiple clients are a usage pattern, not a surface change.)

## The E-gate surface (consolidated — IN SCOPE)

The ONLY HTTP surface change is the prompts endpoints' WIRE SHAPE (item 2):

- `prompt_json` gains `model` → `GET /api/prompts`, `GET /api/prompts/{stage}`,
  the PUT/restore RESPONSES, + the settings `stage_prompts` prop.
- `UpdatePrompt` input gains optional `model`.

**Same-change docs** (STOP-and-add pattern; refine tasks 7.2 precedent):
`docs/parity-matrix.md` (the Stage-prompts-section row L69 — now "Prompts" +
model selector; the four prompts endpoint rows L119-122 — the wire shape carries
model) + `docs/AGENT_API.md` (the prompts section — document the `model` field).
**`tests/parity_matrix_coverage.rs`**: checks route↔matrix correspondence +
phantom endpoints + route tally — NO new route (the model rides the existing
prompts endpoints), so the tally is UNCHANGED + the test stays green; the matrix
row TEXT updates for accuracy. VERIFY (do not assume) — if F1-B adds a route
(e.g. `/api/stage-models`), the E-gate gains a matrix row + a tally bump (another
point for F1-A).

**No E-gate impact**: item 5 (consumes the existing events/stream endpoint);
items 1/4 (display rename — no surface); item 3 (persistence form — the frontmatter
is file-side, the surface is the prompts endpoints already counted).

## GLOSSARY (ADD-only — two entries, no re-anchors)

- **"Prompts section"** (ADDED): the dedicated settings section, displayed as
  "Prompts" (renamed from "Stage prompts" — item 4); the six stage rows with
  source badge + markdown editor + per-stage model selector + Restore (behind
  confirm) + the variables reference; edits save through the sticky bar via the
  prompts parity endpoints. **SUPERSESSION NOTE** (the L199 "Lifetime ticket
  agent" precedent): supersedes the "Settings Stage prompts section" reference in
  the "Stage prompt" entry (L60) — that entry stays as the historical record; the
  section now displays as "Prompts". Add-only (no in-place re-anchor).
- **"Stage model"** (ADDED): the per-stage model selection (item 2) — persisted
  in the stage's md file (F1-A frontmatter), resolved at spawn as the TOP tier of
  the model-pin chain (the owner's absolute precedence), unset = fall-through;
  the selector reuses the D8 discovery; the wire rides the prompts endpoints.

Verified: "OpenCode model" has NO entry (nothing to fix); the "Stage prompt" /
"Prompt variables" / "Destructive action confirmation" entries stay accurate
(their core definitions are unchanged — only the section DISPLAY name moves,
captured by the "Prompts section" supersession note).

## Resolved decisions (recommendations for reviewer adjudication)

1. **One change, not two** (F6). The batch interlocks (item 2's selector lives in
   the pane item 4 renames; item 3's persistence grounds item 2's storage). One
   review cycle + one promotion slot. The E-gate surface is confined to the
   prompts endpoints (not a cleanly separable concern). Bias: one change (the
   previous batch's precedent).
2. **F1 = (A) frontmatter** (recommended) — most literally the pattern the owner
   cites; per-stage self-contained; no new route (E-gate minimized). (B)
   defensible; (C) out (not md). Reviewer adjudicates.
3. **F2 = stage-model TOP tier** (per the owner's absolute wording) — the
   agent-pin interaction (stage model overriding an assigned agent's pin) flagged
   for reviewer.
4. **F3 = content-only Restore (model preserved)** (recommended) — Restore is
   about the prompt; the model is orthogonal. (ii) full wipe is simpler but
   destroys the model choice. Flagged.
5. **F4 = keep the requirement identifier + change the DISPLAY label via MODIFIED
   text** (the coordinator's step-5 framing) — avoids RENAMED-against-unpromoted
   risk; capability `stage-prompts` + testids stay. RENAMED flagged as alternative.
6. **F5 = the settings page subscribes its own stream via `useEventStream`**
   (recommended) — verify multi-client tolerance; a shared-state mechanism is
   heavier (separate Inertia pages).
7. **E-gate IN SCOPE** — the prompts wire shape changes; parity-matrix.md +
   AGENT_API.md same-change; `parity_matrix_coverage.rs` verified (no new route,
   tally unchanged).
8. **Scope discipline** — item 3's general "settings → md?" migration is NOT in
   scope (contradicts add-file-driven-config); scoped to the per-stage model;
   recorded as an OPEN ITEM for owner confirmation (never unprompted).

## Open items for the reviewer

- **F1 (frontmatter vs settings.md)** — the persistence form. Recommendation (A);
  reviewer adjudicates (the swap is mechanical if B).
- **F2 (the agent-pin interaction)** — does a stage model override an assigned
  agent's pin (top tier, per the owner's absolute wording) or sit after it?
  Recommendation: top tier; flagged.
- **F3 (Restore model-preserved vs full wipe)** — recommendation (i) content-only;
  flagged.
- **F4 (RENAMED vs keep-name + display label)** — recommendation keep-name; the
  coordinator's step-5 framing supports it; flagged.
- **The exact frontmatter convention** — `model: <providerID/modelID>` (the pin
  format the registry validates); a minimal, deterministic parse (the design pins
  the CONTRACT — a `model:` key in a `---` block; the parse implementation is the
  builder's).

## Correction round (2026-12-29 — F1): sticky-bar clauses reworked

The owner green-lit the promotion pass (strict order). BEFORE promotions run,
this change's delta carried STALE sticky-bar clauses (recorded in
refine-settings-ux-and-prompt-variables design.md's F1 note) that would
resurrect the sticky Save/Cancel bar over the landed §9/§10 save-behaviour
folds at promotion (MODIFIED replaces wholesale). Correction — delta wording
ONLY; NO code change (the code already carries the landed behaviour):

- settings "Stage prompts settings section": "Edits save via the sticky bar" →
  edits save AUTOMATICALLY — the content editor debounces (~1s idle) and the
  model selector saves IMMEDIATELY, each firing ONE `PUT /api/prompts/{stage}`
  carrying `{content, model}`; no `config_changed` — the GLOSSARY "Prompts
  section" supersession note + §9's landed flow (68c58ef) are the authority.
- its "Editing saves content and model" scenario: "presses the sticky Save" →
  the debounce/idle + immediate triggers; the badge flips IN PLACE (§9).
- stage-prompts "A frontmatter model persists and resolves": "the sticky save
  writes it" → the model selector's immediate save writes it.

Requirement headers UNCHANGED (archive targeting); ADDED-only stacking
preserved; this change stays FOURTH in the promotion order. Verified against
the landed code: §9 (68c58ef — immediate/debounced saves, no bar; the
`settings-save`/`settings-cancel` testids' ABSENCE is pinned at
settings.spec.ts:1021-1022) + the prompts flow (settings.spec.ts:840-857 —
the debounced content PUT; agent-registry.spec.ts:214 — "no sticky bar /
Save click remains").