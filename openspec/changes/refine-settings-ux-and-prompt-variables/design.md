# Design — refine-settings-ux-and-prompt-variables

Owner user-test feedback batch (2026-12-27), five items, one change. This design
covers the system end-to-end per item, the resolved design decisions, and the
two structural questions the coordinator flagged (the variables fork and the
unpromoted-capability resolution).

## Item 1 — Prompt variables: inventory, semantics, mechanism, reference

### The variable reality (grounded)

Full inventory across the six stock prompts (`kanbyte/prompts/*.md`, verified
by grep): `{ticket_ref}` ×28, `{todo_id}` ×2, `{ROLE}` ×1. No other
curly-brace tokens. Two distinct roles the tokens play:

- **PROSE** — "You are the KanByte agent for ticket {ticket_ref}, at the Brief
  stage." The value EXISTS at delivery (the ticket ref is a `deliver_stage_prompt`
  parameter).
- **API PATHS / NAMING PATTERNS** — `/api/tickets/{ticket_ref}`,
  `PATCH /api/todos/{todo_id}/status`, roster names `{ticket_ref} Brief {ROLE}`.
  `{todo_id}` is a RUNTIME value (todos are created DURING the stage — unknown at
  delivery; the agent fills it at call time). `{ROLE}` is roster-naming context
  (the owning agent is not a roster role; roster members are named at spawn).

### The fork resolution — HYBRID (documented + delivery substitution)

The owner's framing ("how they operate and how to include them") expects a
documented, SUPPORTED mechanism. Today there is NO substitution — tokens reach
the agent as literal text and the agent infers values from the connection header
(which carries the real ref, run ids, API base, docroot). That works (the stock
prompts rely on it 28 times) but it is inference, not a mechanism. Decision:

| Variable | Category | Mechanism |
|---|---|---|
| `{ticket_ref}` | delivery-known | **SUBSTITUTED** into the resolved content at delivery |
| `{todo_id}` | runtime | **LITERAL** — agent fills at call time (blanket substitution would be WRONG: the value does not exist at delivery) |
| `{ROLE}` | roster context | **LITERAL** — instructional naming pattern, not a single delivery-time value |
| unknown `{tokens}` | — | **LITERAL** passthrough (documented limitation) |

**Substitution point**: `deliver_stage_prompt` (live_spawn.rs) — after
`stage_prompts::resolve(stage)`, before `send_prompt`: the resolved content
gets `{ticket_ref}` → the real ref (a plain string replace; `ticket_ref` is
already a parameter of the function, so all three call sites — the green-light,
stage-trigger, and brief paths — benefit with no caller changes). Substitution
applies to the RESOLVED content regardless of source (project file or stock),
so custom prompts get the mechanism too.

**Scope boundary (no E-gate)**: substitution is DELIVERY-side only. The editors
and `GET /api/prompts` / `GET /api/prompts/{stage}` keep serving the RAW
template (users edit and read templates; the substitution is a delivery concern).
No endpoint, scope, or event changes — `parity-matrix.md` + `AGENT_API.md` stay
untouched (tasks verify).

**Documented limitations** (in the reference + design): no escape mechanism
(a literal `{ticket_ref}` is always substituted — refs are `KB-<n>`, no braces,
so this is safe in practice; an escape can be added if a real need emerges);
unknown tokens pass through literally (the agent may or may not understand them —
the reference says only the three variables exist).

### The variables reference (where users learn it WHILE customizing)

Lives in the **Stage prompts settings pane** (the surface where users actually
edit) — a reference block (collapsible `<details>` or a helper section under the
existing helper text) listing, for each variable: the token, its meaning, its
category (substituted-at-delivery / literal-runtime / literal-roster), and a
how-to-include example. Plus the passthrough rule + the "only these three exist"
note. Static client-side content in `Settings.tsx` (the variable set is fixed —
a new variable ships with its own reference update in the same change). No
server prop, no endpoint: the reference is documentation, not a write path, so
the "no human-only path" parity principle is not implicated (the WRITE paths —
`PUT /api/prompts/{stage}` — remain parity).

The six stock prompts are NOT re-authored — they already use the tokens as
templates; substitution makes them concrete at delivery. (The owner's earlier
stock-prompt content guidance from add-stage-prompt-files stands.)

## Item 2 — Destructive acts require confirmation (BINDING policy)

### The doctrine (encoded, not one-off)

The owner's principle: every destructive act without undo MUST be accompanied by
a dialog stating (a) what will be destroyed, (b) that there is no undo, and
(c) a cancel opportunity — a user must never press a button and suddenly hit an
irreversible act. Encoded two ways so future changes inherit it:

1. **A spec requirement** (`settings` ADDED "Destructive actions require
   confirmation") stating the policy as a SHALL, repo-wide, with the settings
   surfaces enumerated.
2. **A GLOSSARY entry** ("Destructive action confirmation") — the terminology
   source of truth carries the pattern; future changes adding a destructive
   surface cite it.

### The dialog pattern (matched to the existing application pattern)

The board's red-X delete already implements a confirmation popup
(`DeleteControl.tsx`; board-ui "Stage controls"; GLOSSARY "Red X delete with
confirmation"): a trigger opens a small popup — heading ("Soft-delete {ref}?")
+ description of what happens + Cancel + the destructive button; dismissing
(Cancel / outside click / Escape) makes NO call and emits NO event; confirming
calls the endpoint; failures toast through the shared channel and the popup
stays open for correction. The settings surfaces reuse THIS contract.
Implementation shape (shared component vs settings-local mirror of the same
structure) is the builder's call — the spec pins the BEHAVIOR contract, not the
component layout. The destructive button carries the destructive styling (red),
matching DeleteControl.

**Dialog copy contract** (what the dialog must say, per the owner):
- Restore default: names the stage + that the project's prompt file will be
  OVERWRITTEN with kanbyte's stock default + that the custom content is
  destroyed + that kanbyte offers NO undo in-app (honest note: if the prompt
  file is committed, git can restore it) + Cancel.
- Clear override: names the key + that its kanbyte.env entry will be REMOVED +
  that the value falls back to the built-in default + that there is no in-app
  undo (re-entering the value is manual) + Cancel.

### The destructive-surface audit (include / defer, with reasons)

| # | Surface | Destructive? | Verdict |
|---|---|---|---|
| 1 | **Restore default** (Stage prompts pane) | YES — overwrites the project prompt file; no in-app undo | **INCLUDE** (confirmation dialog, this change) |
| 2 | **Clear override** (registry rows, `source: file`) | YES — removes the kanbyte.env entry; no in-app undo (manual re-entry) | **INCLUDE** (confirmation dialog, this change) |
| 3 | Red X ticket delete (board) | Soft delete — reversible (agents restore); already gated | **COVERED** — existing confirmation popup (board-ui + GLOSSARY); no change |
| 4 | Brief restart (board) | NO — resets the ticket to Brief PRESERVING all tickets + history + versioned artifacts, seeding learnings (ticket-lifecycle "Restart via Brief"; GLOSSARY "Brief (action)") | **NO CHANGE** — non-destructive; already gated behind the PromptDialog (learnings input) |
| 5 | Launch-menu Start-new-session / Reconnect | NO — recovery actions; sessions soft-archived (reversible), artifacts persist | **NO CHANGE** — non-destructive |
| 6 | Assign/unassign, todo pause/edit, green-light, Go, Create Spec/Tasks | NO — state transitions, additive or reversible | **NO CHANGE** — non-destructive |
| 7 | Session soft-archive / herdr workspace close at Done | Lifecycle operations, soft/recoverable; not user-facing destructive buttons | **NO CHANGE** — non-destructive |
| 8 | CLI `prompts-init --force` / uninstall `rm -rf .kanbyte/` | Destructive flags, but CLI — no UI surface | **DEFERRED** (reason: dialogs are a UI pattern; CLI destructive acts are explicit opt-in by design — `--force` / the documented `rm -rf`; no button to interpose) |
| 9 | `DELETE /api/agents/{name}` (agents::destroy) | Destructive — irreversible without re-issue; API-only | **DEFERRED** — NO UI surface today (the Agents group is a reserved namespace / gap G4, no implemented items); confirmation required when agent-management UI ships |
| 10 | `DELETE /api/tokens/{id}` (tokens::revoke) | Destructive — irreversible without re-issue; API-only | **DEFERRED** — no revoke control in the UI (token management is API-only); confirmation required when token-management UI ships |

The policy requirement + this audit make the coverage explicit: every current
destructive UI surface is either confirmed (1, 2, 3) or non-destructive (4–7);
the CLI class (8) and the API-only destructive endpoints (9–10 — agents/destroy,
tokens/revoke) are deferred with reasons recorded (no UI surface — no button to
interpose; the policy is UI-scoped).

## Item 3 — Settings header: brand top-left, X sole exit

- **Remove** the "← Board" button (Settings.tsx L967-974).
- **Restore the KanByte brand** top-left — the board header's treatment
  (`<h1 className="text-lg font-semibold">KanByte</h1>`, Board.tsx L117) —
  followed by the "Settings" page label (muted, beside or under the brand; the
  pane headings stay as they are).
- **The close-X becomes the SOLE exit** (top-right, unchanged: `router.visit('/')`,
  aria-label "Close settings", testid `settings-close`). The code comment at
  L997-1000 ("unique — the ← Board button keeps 'Back to the board'") is
  reconciled: the X is now the only exit.
- Spec: MODIFIED "Settings header top-right controls" (the left-side clause:
  brand + label, no ← Board) + MODIFIED "Close control returns to the board"
  (X = sole exit; the "← Board … stays in place" clause removed). Both stack on
  MAIN text (verified: neither the redesign delta — no settings delta — nor
  add-stage-prompt-files touches them).
- The "Existing settings invariants are preserved" requirement's "back-to-board
  affordance" is NOT regressed — the X preserves it (the invariant names the
  affordance, not the ← Board button specifically; no change to that requirement).

## Item 4 — Model select overflow (no spec delta)

Root cause: a native `<select>` sizes its closed width to its LONGEST option;
the discovered-model picker's options carry long names ("…Strata fastest
(llama-local/qwen4-35b-a3b-strata)"), forcing the select past the card edge.
The row container is `ml-auto flex flex-wrap items-center gap-2` — the wide
select is the overflow source (the text input beside it is already `w-64`).

Fix (task-level; the row-layout requirement pins arrangement, not width — no
spec delta): constrain the picker select (and the option-value select, same
family) — `min-w-0` + a `max-w` bound within the flex row, truncating the
visible selected text so the closed control never exceeds the card; the full
option text stays available in the open dropdown + the `title`. Pinned by a
Playwright no-horizontal-overflow check on the Agent runtime pane (scrollWidth
≤ clientWidth at a narrow viewport), per the existing e2e patterns.

## Item 5 — One sticky save button

### Mechanics

ONE **sticky action bar** — `position: sticky; bottom: 0` within the settings
page's scroll flow — ALWAYS visible regardless of scroll, on EVERY section. It
carries:

- **Save** (single, `settings-save` testid preserved): commits the ACTIVE
  section's drafts, section-aware:
  - registry items: one `PUT /api/settings/{key}` per changed item — one
    `config_changed` event per changed key; successful saves stand on partial
    failure (existing semantics).
  - Stage prompts pane: one `PUT /api/prompts/{stage}` per changed stage — no
    `config_changed` (the dedicated-section semantics, unchanged).
  - disabled when the active section has no changed drafts.
- **Cancel** (`settings-cancel` testid preserved): discards the ACTIVE section's
  drafts, no requests (existing semantics).

The per-pane footer (Settings.tsx L1090-1113) loses Save/Cancel (removed — the
bar replaces it). The Stage prompts pane's PER-ROW Saves (`stage-prompt-save-*`)
are removed — its edits fold into the sticky bar (the owner's "one save
button"). Restore default stays PER-ROW (it is not a draft action) — now behind
its confirmation dialog (item 2). Reload-after-write + shared toast channel +
thin-client props: unchanged. The "selection survives a save" deep-link
behavior: unchanged (the section param rides the reload).

### Why section-aware (not page-wide)

Drafts are already tracked per pane (`savePane(activeGroup.items)` /
`cancelPane`); the bar saves what the user is looking at — matching the current
mental model and keeping the prompts pane's no-`config_changed` semantics clean.
A page-wide save would mix endpoint families and surprise the user.

## The unpromoted-capability resolution (structural — probe-verified)

This change's `stage-prompts` delta is ADDED-only ("Stage prompt variables")
against a capability that exists ONLY in add-stage-prompt-files' deltas (not in
main — implemented at `ea03d4a` but UNPROMOTED) — exactly what openspec permits
for a new/unpromoted spec, so there is NO cross-capability MODIFIED anywhere.
"Stage prompts settings section" is a SETTINGS-capability requirement (add-stage-
prompt-files ADDED it in its OWN `settings` delta), and this change's MODIFIED
for it lives in the `settings` delta, stacking on that ADDED text. The other
`settings` MODIFIEDs stack on add-stage-prompt-files' R1 "Draft-then-save
editing" text and on current main (header / close-control — untouched by any
prior change).

**Empirical probe** (scratch change, validated, removed): `openspec validate
--all --strict` ACCEPTS deltas against unpromoted capabilities — 13/13 green
with the probe present; the tool emits an informational "Archive would refuse
this delta" note (an ARCHIVE-time constraint, not a validate-time failure).
**Post-R1 shape (SPEC-REVIEWER correction applied):** there is NO
cross-capability MODIFIED anywhere. The `stage-prompts` delta is ADDED-only —
exactly what openspec permits for a new/unpromoted spec. The `settings` delta's
four MODIFIEDs: three target requirements that exist in CURRENT MAIN
(header, close-control, draft-then-save); one ("Stage prompts settings
section") targets a requirement that exists only in add-stage-prompt-files'
settings delta — the validator accepts it and emits the requirement-level INFO
("settings MODIFIED failed for header 'Stage prompts settings section' - not
found"), the same archive-time constraint. It is resolved by the STRICT
promotion order: redesign-single-ticket-lifecycle → add-stage-prompt-files →
THIS change. By this change's archive time, the `stage-prompts` capability and
the "Stage prompts settings section" requirement exist in main, so the archive
accepts. **Resolution: stack via MODIFIED/ADDED (correct capability); validate
green is the acceptance bar (met); the promotion order guarantees archive
legality.** Recorded in the proposal; the coordinator owns promotion (owner-
gated, never unprompted).

## E-gate impact: NONE (verified)

No HTTP surface change: no new endpoint, scope, or event. Confirmation dialogs
+ sticky bar + header + overflow fix are client-side; variable substitution is
delivery-side (no endpoint serves substituted content — the editors and
`GET /api/prompts` keep the raw template); the variables reference is static
client content. `parity-matrix.md` + `AGENT_API.md` stay unchanged — tasks
verify (and the `parity_matrix_coverage.rs` E-gate stays green trivially).

## GLOSSARY (ADD-only — two entries, no re-anchors)

- **"Prompt variables"** (ADDED): the three curly-brace tokens in stage prompts
  + their categories (delivery-substituted `{ticket_ref}` / runtime-literal
  `{todo_id}` / roster-context-literal `{ROLE}`) + the unknown-token passthrough
  + the Stage prompts pane reference as the user-facing listing.
- **"Destructive action confirmation"** (ADDED): the owner's binding doctrine —
  every destructive act without undo in kanbyte is gated by a dialog stating
  what is destroyed + no undo + cancel; dismiss = no call/no event; the board
  red-X popup is the canonical instance; the settings surfaces (Restore default,
  Clear override) are instances.

Verified: NO existing GLOSSARY entry goes stale (Stage prompt / Stage prompt
seed / Red X / Prompt dialog / Brief (action) / ConfigChanged all remain
accurate) — no in-place re-anchors needed (cleaner than add-stage-prompt-files'
task 6.1).

## Resolved decisions

1. **One change, not two.** The batch is interlocking (item 2's Restore
   confirmation lives in the pane item 1's reference lives in; item 5 reverses
   the same pane's saves). One review cycle, one promotion slot after
   add-stage-prompt-files. The coordinator's two-change split (variables vs
   settings-UX) would split item 2 awkwardly.
2. **Variables: hybrid** (documented + delivery substitution for
   `{ticket_ref}`; `{todo_id}`/`{ROLE}` literal). A documented mechanism, not
   inference; `{ticket_ref}` is the only unambiguous delivery-known value (the
   param is already in scope at the substitution point).
3. **Substitution is delivery-side only** — editors + `GET /api/prompts` serve
   the raw template; no E-gate impact.
4. **The variables reference is static client content in the Stage prompts
   pane** (the surface where users customize); not a server prop, not an
   endpoint (documentation, not a write path — parity unaffected).
5. **The confirmation policy is encoded as a spec requirement + GLOSSARY entry**
   (binding, inheritable), with the dialog behavior matched to the existing
   DeleteControl pattern. Component shape is the builder's call.
6. **Audit discipline**: every destructive surface is INCLUDED (Restore default,
   Clear override) or recorded with an explicit deferral/reason (board red-X =
   covered; Brief-restart/launch/assign/etc. = non-destructive; CLI =
   explicit-by-design). No silent gaps.
7. **Sticky save is section-aware** (saves the active section's drafts via that
   section's endpoints) — one bar, one Save, always visible; per-pane footers +
   per-row prompt Saves removed; Restore stays per-row.
8. **Header: brand top-left + X sole exit** (← Board removed); two MODIFIEDs on
   main text (no prior change touches them).
9. **Model overflow: task-level fix** (constrain the selects; Playwright
   no-overflow pin) — no spec delta (the row-layout requirement pins
   arrangement, not width).
10. **Stacking via MODIFIED/ADDED against the unpromoted stage-prompts
    capability** (probe-verified validate-green; promotion order guarantees
    archive legality).

## Open items for the reviewer

- Whether the hybrid variable mechanism (substituting `{ticket_ref}` at
  delivery) is the right depth vs documentation-only — the design argues the
  owner's "how they operate" framing expects a real mechanism, and the change
  is small (one replace at a point where the value is already in scope). If the
  reviewer prefers documentation-only, the fork collapses to option (a) and the
  substitution task drops.
- Whether the sticky bar should ALSO carry a per-section "Restore all to stock"
  or any prompts-pane aggregate action — the design keeps Restore per-row (it
  is a per-stage destructive act with its own confirmation); flagged in case the
  reviewer reads the owner's "sticky nav" as wanting more in the bar.
- The exact dialog copy for the two settings confirmations (the design pins the
  CONTRACT — what-destroyed + no-undo + cancel + the honest git note — not
  every word).

## Save-behaviour unification (owner directive 2026-12-29)

The owner user-tested dev :8000 in DARK MODE and returned a save-behaviour
directive that REVERSES this change's item-5 sticky-save mechanic. Verbatim
intent:

- **Immediate save, no Save click, no refresh** for dropdowns/selects,
  toggles/switches, and the appearance THEME (the theme must apply without a
  manual refresh).
- **Debounced save** for large text inputs (textareas / stage prompts): fire once
  typing stops for ~1s (idle debounce), NOT per keystroke.
- **Per-field save feedback in ALL cases**: GREEN on success / RED on failure,
  scoped per config field (not just a global toast).
- The per-row **Clear override** (already immediate: DELETE + reload) is the model
  the owner wants everywhere — keep it.

### Mechanics investigation (grounding — what exists today)

- **Registry rows** (`SettingDraft`, Settings.tsx): draft-then-save via ONE
  sticky action bar; Save fires one `PUT /api/settings/{key}` per changed field →
  `router.reload()` (server stays truth); Cancel discards drafts; partial failure
  toasts + keeps the failed draft. (Item 5, task §6.)
- **Theme**: the board/header toggle is ALREADY immediate + optimistic
  (`lib/theme.ts` — optimistic DOM flip → `PUT /api/settings/theme`, revert +
  surfaced error on failure). BUT the Appearance pane's theme SELECT is a plain
  draft → it needs the Save bar → `router.reload()`. THAT is the owner's exact
  complaint ("theme change requires save + refresh").
- **Clear override**: already immediate (DELETE + `router.reload()`), gated behind
  the item-2 confirmation — the target behaviour, keep.
- **Stage prompts**: sticky-bar save, one `PUT /api/prompts/{stage}` per changed
  stage (no `config_changed`).
- **e2e pins**: `settings.spec.ts` clicks `settings-save` in ~10 tests +
  `settings-cancel` in 2 (the whole draft-then-save contract); `design-
  system.spec.ts:223` pins the DISABLED sticky Save's visibility in both themes
  (born from the owner's earlier "I cannot see a save button" dark-mode report).
  The bar's removal reworks both — builder task §9.4.

### Vehicle — FOLD into this change (not a new change dir)

This directive reverses pins THIS change owns: the MODIFIED "Draft-then-save
editing" (sticky bar + explicit Save) and "Stage prompts settings section"
(sticky-bar save). Folding keeps ONE coherent requirement lineage in the
unpromoted stack. A separate ADDED-only change would CONTRADICT this one in the
stack ("edits save through the sticky action bar" vs "saves immediately") — both
unpromoted, so archive order would become load-bearing and the contradiction
would persist until archived. Precedent: D9 folded into
`normalize-brand-name-and-add-logo` (appended design + tasks §9, revised
requirement content in place, headers kept for archive targeting). Scope fits:
this change IS settings-UX refinement (item 5 was the save bar). ADDED-only
stacking is preserved for the genuinely-new "Per-field save status feedback"
requirement (added under this change's existing ADDED section — no new change
dir, no new MODIFIED-against-main header). Promotion order is unaffected (this
change stays THIRD; the folded work rides its promotion).

### Forward-stack staleness — FOURTH + FIFTH need correction rounds (F1)

The fold leaves two later-unpromoted deltas pinning the now-SUPERSEDED sticky bar;
at their promotion each would OVERWRITE this fold's content (MODIFIED replaces
wholesale):

- **FOURTH** (`refine-settings-prompts-and-stage-models`): settings delta "Edits
  save via the sticky bar" + scenario "presses the sticky Save"; its stage-prompts
  delta "the sticky save writes it."
- **FIFTH** (`establish-design-system-and-ui-consistency`): settings delta "ONE
  sticky action bar holding a single Save and Cancel" + scenarios "The sticky bar
  is always visible" / "Dedicated sections save through the bar"; its design-system
  delta "the sticky save bar (or any primary CTA)."

**Correction required before either promotes**: the owner directive (2026-12-29)
supersedes the sticky-bar mechanic, so FOURTH + FIFTH need content-rework
correction rounds reworking their sticky-bar clauses; this fold's content is
authoritative from THIRD's promotion onward. Promoting FOURTH or FIFTH as-is would
resurrect the sticky bar in main over this fold. Record-completeness note only —
no decision in this change changes.

**RESOLVED (2026-12-29 — the Task B correction round):** both deltas'
sticky-bar clauses were reworked IN PLACE to the landed behaviour (FOURTH:
the settings "Stage prompts settings section" body + its "Editing saves
content and model" scenario + the stage-prompts "A frontmatter model
persists and resolves" scenario; FIFTH: the settings "Draft-then-save
editing" body + scenarios + the design-system "Primary action colour" body +
scenario). Requirement headers intact (archive targeting), ADDED-only
stacking preserved, no code change (the code already carries the landed
behaviour). Record: the correction-round sections in each change's design.md.

### Decisions

1. **Immediate** for selects/toggles/theme (PUT on change); **~1s idle debounce**
   for text inputs (one PUT per field after typing stops). The sticky Save/Cancel
   bar is REMOVED — Cancel goes with it (no accumulated drafts to discard under
   auto-save; a textarea's unsaved text simply hasn't fired its debounce yet).
2. **Theme select routes through the existing optimistic `lib/theme.ts` path** —
   the Appearance select and the board toggle share one mechanism, so the theme
   applies without a refresh (the owner's core ask). No new theme plumbing.
3. **Per-field green/red feedback** is a NEW ADDED requirement (scoped per row,
   not just a toast); failures keep the field's value for correction.
4. **Audit unchanged**: one `config_changed` event per changed key (each immediate
   PUT still logs it); stage prompts still fire no `config_changed`.
5. **Clear override unchanged**: immediate, behind its confirmation — now also
   reporting through the per-field channel.
6. **Frontend-only** (resources/js): the PUT/DELETE/prompts endpoints already
   exist; debounce + per-field feedback are client-side. ZERO src/ Rust, E-gate
   OUT, cargo NOT required.
7. **No full-page reload per change**: the row reflects its saved value in place
   (optimistic), so editing is not interrupted; the server stays truth via the
   audit/config store. (A targeted refresh of the row's source badge is the
   builder's call; the spec pins the OBSERVABLE — no Save click, no manual
   refresh, per-field outcome.)

### Requirement-name note

The MODIFIED requirement keeps its header "Draft-then-save editing" so the delta
still targets the main spec's existing header (MODIFIED matching is exact) —
archive-safe. The content is re-scoped to immediate/debounced save; "draft" still
holds for text inputs (their unsaved text IS a draft until the debounce fires).
RENAMED is a reviewer option (the openspec parser supports `{from, to}`) but is
NOT used here: renaming against an unpromoted stacked requirement risks
archive-order ambiguity, and the D9 precedent kept headers. The GLOSSARY
supersession notes + this section carry the re-scope record.

### GLOSSARY supersession plan (builder task §9.5 — ADD-only notes, no deletes)

Four entries pin the reversed mechanic and get a dated SUPERSESSION NOTE appended
(the established add-only pattern):

- **"Draft-then-save"** — the pane-footer/Save-bar editing model.
- **"Settings row layout"** — its "Cancel/Save footer … draft-then-save model
  unchanged" clause.
- **"Prompts section"** — "Edits save through the sticky bar."
- **"Design system"** — "the sticky save bar's treatment becomes the system-wide
  standard" + the sticky Save as a primary-action exemplar. (The FOCUS_RING
  standard itself survives; only the sticky-bar INSTANCE is superseded.)

### Open items for the reviewer (save-behaviour)

- Whether removing Cancel entirely is right (the owner asked for no Save click;
  auto-save leaves no discard target) — or whether a per-field "revert"
  affordance is wanted for textareas mid-debounce. The design keeps it simple (no
  Cancel); flagged in case the owner reads "no Save click" as still wanting undo.
- The exact debounce interval (~1s is the owner's "~1s"); the spec pins "~1s
  idle," the builder may tune. Flagged for confirmation.
- Whether the per-field indicator should auto-clear after success or persist until
  the next change. The spec pins the observable (green on success); the clearance
  timing is the builder's call. Flagged for confirmation. **(RESOLVED by the
  save-feedback fade directive below — the owner has called it.)**

## Save-feedback fade (owner directive 2026-12-29 — cycle 2)

The owner user-tested the §9 save flow and returned a follow-up directive on the
indicator lifecycle. Verbatim: "when it sats 'Saved' or gives other ui feedback,
have it disapear with a fade after 3 seconds" — clarified: "exception is an error
which must stay."

### What it overrides

- §9.3's "the indicator settles/clears after success" — CONCRETIZED: SUCCESS
  fades out + auto-dismisses ~3s after landing.
- The builder's recorded decision "the indicator PERSISTS until the field's next
  edit (deterministic + symmetric — the 'settles after success' reading; no
  clearance timer); a failed save keeps the field's value for correction"
  (Settings.tsx:120-125 + :1392-1394 — `clearStatus` fired from
  `onImmediateSave`/`onDebouncedSave` + the prompt-flow equivalents). The
  owner's rule REVERSES the failed half: RED must STAY — it survives the
  correction edit until the next save outcome replaces it.
- This RESOLVES the save-behaviour open item above (the clearance timing was the
  builder's call; the owner has now called it).

### The precise dismiss-trigger reading (recorded)

- GREEN ("Saved"): lands on a successful save → fades out → auto-dismisses ~3s
  after landing, no user action. BOTH the config rows and the stage-prompt rows
  (one `SaveStatus` component).
- RED (failure + the API's message): PERSISTS — no fade, no timer, no
  clear-on-edit — until the FIELD'S NEXT SAVE LANDS: a success replaces it with
  green (which then fades ~3s); a further failure replaces it with the new API
  message (still persisting). The error stays visible THROUGH the user's
  correction so the signal is not lost mid-fix; it is replaced by the corrected
  save's outcome. (Reading recorded for confirmation — the owner's "must stay"
  names no explicit dismiss point; "until the next save lands" is the natural
  resolution of a failed save.)

### Mechanics grounding

- `SaveStatus` (Settings.tsx:142-157) renders from the page-level `fieldStatus`
  map (:1179); `writeStatus`/`clearStatus` (:1395-1407); clear-on-edit fires from
  `onImmediateSave` (:1472), `onDebouncedSave` (:1485), and the prompt-flow
  equivalents (:1538, :1563).
- E2E: the immediate `Saved` pins (settings.spec.ts:165/:249/:397/:438/:854,
  design-system.spec.ts:247-254 incl. the per-theme colour check) all assert
  within ~1s of the PUT — the ~3s window does not flake them. NO persistence-style
  pin exists today. NEW legs must pin DETACHMENT (`toHaveCount(0)`): Playwright
  counts an `opacity:0` element as VISIBLE, so a visibility-only pin would not
  prove dismissal.
- GLOSSARY: verified — NO entry pins the indicator's LIFECYCLE (the §9
  supersession notes record the indicator's EXISTENCE + tokens, not its timing;
  the "persists until next edit" decision lives in code comments only). No
  add-only supersession note required; the spec delta + this section carry the
  record.

### ActionToasts — the owner's "other ui feedback" (finding + recommendation)

The shared action-toast channel (ActionToasts.tsx) ALREADY auto-dismisses —
`TOAST_TTL_MS = 6_000` + click-to-dismiss (the established Phase F-2 /
design-system design: the ONE error surface, danger family). Two notes:
- It is an ERROR-ONLY channel (boardActions pushes failures only), so a BROAD
  reading of "errors must stay" would collide with its 6s TTL.
- Recommendation (non-gating, for the reviewer): leave the toast channel
  UNCHANGED — the directive's subject is the save-feedback indicator ("when it
  says 'Saved'"); the toast TTL is pinned design-system design on a separate
  channel. If the owner wants persistent error toasts (or a fade animation on
  them), that is a follow-up directive, not this fold.

### Vehicle — FOLD into this change (D9/§9 precedent)

The directive reverses/resolves pins THIS change owns (§9.3's clearance reading,
the builder's recorded no-timer decision, the open item above) — the established
fold criterion ("fold ONLY when reversing pins the host change OWNS"). The D9
precedent (§9's own fold) is the template: revised requirement content IN PLACE
("Per-field save status feedback" — still ADDED against main, still unpromoted,
header kept for archive targeting), appended design section + tasks §10. A
separate ADDED-only change would leave two unpromoted deltas pinning conflicting
indicator lifecycles in the same stack — the exact contradiction the §9 fold's
vehicle section avoided. ADDED-only stacking preserved (main has no save-status
requirement). Promotion order unaffected (this change stays THIRD; the folded
work rides its promotion).

### Open items for the reviewer (fade)

- The RED dismiss-trigger reading ("until the field's next save lands" — NOT on
  mere edit) — recorded above; confirm or correct.
- The ActionToasts recommendation (leave unchanged; the error-only-channel
  tension noted) — confirm.
- Whether an intermediate edit clears a still-visible GREEN early (the pinned
  observable is the ~3s dismissal) — builder's call, flagged.
- The fade mechanism (CSS transition → unmount vs. animation) + the exact window
  (~3s = the owner's figure; the spec pins "~3s") — builder's call; the e2e pins
  DETACHMENT after the window, not the animation itself.