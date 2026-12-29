# Proposal — refine-settings-ux-and-prompt-variables

> **ADDENDUM (2026-12-29, owner directive — save-behaviour unification).** The
> owner user-tested dev :8000 in dark mode and directed a save-model reversal of
> this change's item-5 sticky save: dropdowns/selects, toggles, and the theme
> save IMMEDIATELY (no Save click, no refresh — the theme applies without a
> manual refresh); large text inputs (stage prompts) save DEBOUNCED (~1s idle);
> every save reports GREEN/RED feedback scoped PER FIELD. The sticky Save/Cancel
> bar is REMOVED; Clear override stays immediate. FOLDED into this change (it owns
> the reversed pins — a separate change would contradict it in the unpromoted
> stack): see design.md "Save-behaviour unification", tasks §9, the revised
> "Draft-then-save editing" / "Stage prompts settings section" MODIFIEDs, and the
> new ADDED "Per-field save status feedback" requirement. The original five items
> below stand unchanged.

## Why

The owner user-tested dev :8000 with the just-landed add-stage-prompt-files
feature (2026-12-27) and returned five feedback items as ONE batch:

1. **Prompt variables need listing + explanation.** Stage prompts carry
   curly-brace tokens (`{ticket_ref}`, `{todo_id}`, `{ROLE}`) that users
   customizing their prompt files must be able to understand: which variables
   exist, what each means, how it operates, and how to include them.
2. **Destructive acts require confirmation dialogs.** Restore-default (the
   Stage prompts pane) overwrites the project's prompt file with stock content
   — the user's customization is destroyed with no in-app undo. The owner's
   principle is BINDING and repo-wide: EVERY destructive act without undo must
   be accompanied by a dialog stating what will be destroyed, that there is no
   undo, and offering cancel — so a user never presses a button and suddenly
   hits an irreversible act.
3. **Settings header: remove "← Board", restore the KanByte logo.** The
   "← Board" button top-left is bad UI (a second exit path); the KanByte brand
   belongs top-left and the top-right X is the (fine) sole exit.
4. **Model dropdown overflows.** The OpenCode model select in the Agent runtime
   pane extends past the right edge of the UI (screenshot evidence) — long
   option text ("Qwen4-35B-A3B-262K Strata fastest (llama-local/…)") forces the
   native select wider than the card.
5. **One sticky save button.** On every settings section, the Save button must
   be visible no matter where the user is scrolling — final intent: ONE save
   button, always present on screen.

## What Changes

One change covering the batch (the items are interlocking — item 2's Restore
confirmation lives in the same pane as item 1's variables reference, and item 5
reverses the same pane's save mechanics):

- **Prompt variables (item 1).** A documented, supported variable mechanism:
  `{ticket_ref}` (delivery-known) is SUBSTITUTED into the resolved prompt at
  delivery (`deliver_stage_prompt`); `{todo_id}` (runtime — the todo is created
  during the stage, unknown at delivery) and `{ROLE}` (roster-naming context)
  stay LITERAL by design. The Stage prompts settings pane carries a variables
  reference (the three variables, their semantics, how to include them, and the
  unknown-token passthrough rule). No endpoint change — substitution is
  delivery-side; the editors and `GET /api/prompts` keep showing the raw
  template.
- **Destructive-act confirmation (item 2).** A binding confirmation-dialog
  policy (encode-in-spec so future changes inherit it) + the two settings
  surfaces that lack it: Stage prompts **Restore default** and registry rows'
  **Clear override**. Pattern matched to the existing board red-X confirmation
  popup (DeleteControl). Full destructive-surface audit recorded in design.md —
  board red-X (already confirmed + soft), Brief-restart (non-destructive,
  preserves history), launch-menu restarts (recovery, soft-archived), CLI
  `--force`/uninstall (explicit-by-design flags, no UI surface) — included or
  explicitly deferred with reasons.
- **Settings header (item 3).** "← Board" removed; KanByte brand (the board
  header's treatment) top-left + Settings page label; the close-X becomes the
  sole exit.
- **Model select overflow (item 4).** The discovered-model picker (and the
  option-value select) constrained so they never exceed the card bounds; no
  spec delta (the row-layout requirement pins arrangement, not width) — pinned
  by a Playwright no-horizontal-overflow check instead.
- **Sticky save (item 5).** ONE sticky action bar (Save + Cancel), always
  visible regardless of scroll, on every settings section — section-aware:
  registry items save via `PUT /api/settings/{key}` (one `config_changed` per
  key), the Stage prompts pane via `PUT /api/prompts/{stage}` per changed stage
  (no `config_changed`). Per-pane footers and the prompts pane's per-row Saves
  are replaced by the single bar.

## Impact

- **Capabilities**: `settings` (4 MODIFIED + 1 ADDED) and `stage-prompts`
  (1 ADDED).
- **Unpromoted-capability stacking (resolved — probe-verified)**: this change
  stacks on TWO unpromoted predecessors — `redesign-single-ticket-lifecycle`
  and `add-stage-prompt-files`. Its `settings` delta MODIFIES "Stage prompts
  settings section" — a SETTINGS-capability requirement that add-stage-prompt-
  files ADDED in its OWN settings delta (not in main) — and its `stage-prompts`
  delta is ADDED-only ("Stage prompt variables") against a capability likewise
  not in main; NO cross-capability MODIFIED exists. An empirical validator probe
  confirmed: `openspec validate
  --all --strict` accepts MODIFIED/ADDED against unpromoted capabilities
  (13/13 green with the probe present), emitting an informational "Archive would
  refuse this delta" note; the current package's note is requirement-level
  ("settings MODIFIED failed for header 'Stage prompts settings section' - not
  found" — the requirement is still unpromoted), an ARCHIVE-time constraint
  resolved by the STRICT promotion order — redesign FIRST, then
  add-stage-prompt-files, THEN this change (by this change's archive time the
  base specs exist). Stated in the proposal per the coordinator's direction;
  promotion order recorded for the coordinator.
- **No E-gate impact (verified)**: no HTTP surface change — no new endpoint,
  scope, or event; confirmation dialogs and the sticky bar are client-side;
  variable substitution is delivery-side; the variables reference is static
  client content. `parity-matrix.md` + `AGENT_API.md` stay unchanged (tasks
  verify).
- **GLOSSARY**: ADD-only — two new entries ("Prompt variables", "Destructive
  action confirmation"); no in-place re-anchors needed (verified: no existing
  entry goes stale — Stage prompt / Stage prompt seed / Red X / Prompt dialog /
  Brief (action) all remain accurate).
- **Promotion order** (for the coordinator): redesign-single-ticket-lifecycle →
  add-stage-prompt-files → THIS change. Never promote unprompted.
- **Standing rules held**: no live agents; strays 0/0; dev :8000 + live_spawn
  gate untouched during planning; forward-only (no new migration).