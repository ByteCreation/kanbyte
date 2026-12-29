# Tasks — refine-settings-ux-and-prompt-variables

Phased; each phase lands with its tests green. Standing rules throughout: no
live agents as a side effect of any test (Playwright spawn-off; hermetic herdr);
strays 0/0 before AND after every run; D1 isolation for any test-generated code
(`~/work/kanbyte-workspaces/<ref>/work/`); the repo is read-only to testing;
forward-only migrations (NONE expected for this change); `serve` does NOT
auto-migrate.

## 1. Prompt variables — delivery substitution (item 1)

- [x] 1.1 In `deliver_stage_prompt` (`src/application/live_spawn.rs`), after
  `stage_prompts::resolve(stage)` and before `send_prompt`, substitute
  `{ticket_ref}` → the real `ticket_ref` in the resolved content (plain string
  replace; the param is already in scope — no caller changes; all three call
  sites — green-light L194, stage-trigger L609, brief L631 — benefit). Apply to
  the RESOLVED content regardless of source (project file or stock). `{todo_id}`,
  `{ROLE}`, and unknown `{tokens}` stay LITERAL (no substitution for them).
- [x] 1.2 Hermetic tests (fake driver, no live agents): `{ticket_ref}` in a
  project prompt file is substituted at delivery; stock prompts deliver concrete
  refs; `{todo_id}`/`{ROLE}`/unknown tokens arrive literal; custom + stock
  sources both substitute. Delivery-path tests follow the existing
  `live_spawn`/`delivery` test patterns (the add-stage-prompt-files delivery
  tests are the template).
- [x] 1.3 Confirm the READ paths are untouched: `GET /api/prompts` +
  `GET /api/prompts/{stage}` + the settings editors keep serving the RAW
  template (no substitution) — pin with a test or assertion so the boundary is
  not accidentally crossed.

## 2. Prompt variables — the pane reference (item 1)

- [x] 2.1 Add the variables reference to the Stage prompts pane
  (`Settings.tsx` `StagePromptsPane`): a collapsible/reference block under the
  existing helper text listing the three variables — token, meaning, category
  (substituted-at-delivery / literal-runtime / literal-roster), how-to-include
  example — plus the unknown-token passthrough rule + "only these three exist"
  note. Static client-side content (no server prop, no endpoint).
- [x] 2.2 Playwright: the reference renders in the Stage prompts pane with all
  three variables + the passthrough rule (spawn-off).

## 3. Destructive-act confirmations (item 2)

- [x] 3.1 Build the confirmation dialog matching the DeleteControl contract
  (popup: heading + what-will-be-happens description + Cancel + destructive
  button; dismiss via Cancel/outside-click/Escape = NO call, NO event; failure
  = shared-toast + dialog stays open). Shared component or settings-local mirror
  — builder's call; the behavior contract is what the tests pin.
- [x] 3.2 **Restore default** (Stage prompts pane): gate `restore()` behind the
  confirmation — dialog names the stage, states the project's prompt file will
  be OVERWRITTEN with stock (custom content destroyed, no in-app undo; honest
  git-restore note), Cancel. Confirm fires `POST /api/prompts/{stage}/restore-default`;
  dismiss fires nothing.
- [x] 3.3 **Clear override** (registry rows, `source: file`): gate `clear()`
  behind the confirmation — dialog names the key, states the kanbyte.env entry
  will be REMOVED (value falls back to the built-in default, no in-app undo —
  manual re-entry), Cancel. Confirm fires `DELETE /api/settings/{key}`; dismiss
  fires nothing.
- [x] 3.4 Tests (hermetic + Playwright spawn-off): Restore + Clear each open the
  dialog; dismiss (Cancel/outside/Escape) → no request, no event, state
  unchanged; confirm → the endpoint fires + the action lands; failure → toast +
  dialog stays. The existing red-X confirmation (DeleteControl) is NOT regressed.
- [x] 3.5 Audit verification (design.md's table): confirm the board red-X still
  gates behind its popup; Brief-restart, launch-menu restarts, assign/unassign,
  todo pause/edit, green-light/Go/Create-Spec/Tasks remain unchanged (classified
  non-destructive / already-confirmed); CLI `--force`/uninstall unchanged
  (deferred, reason recorded). No code change for those surfaces.

## 4. Settings header — brand + sole exit (item 3)

- [x] 4.1 Remove the "← Board" button (`Settings.tsx` L967-974); restore the
  KanByte brand top-left (the board header's treatment — `<h1
  className="text-lg font-semibold">KanByte</h1>`) + the "Settings" page label
  (muted, beside the brand). Reconcile the close-X comment (L997-1000): the X is
  now the SOLE exit (unchanged: `router.visit('/')`, aria-label "Close settings",
  testid `settings-close`).
- [x] 4.2 Playwright: the brand renders top-left; NO "← Board" button; the X is
  the only header exit and navigates to `/`; theme toggle + close order unchanged
  (settings-header-controls contract intact).

## 5. Model select overflow (item 4)

- [x] 5.1 Constrain the discovered-model picker select + the option-value select
  (`Settings.tsx` L226/L252): `min-w-0` + a `max-w` bound within the
  `flex flex-wrap` row so the closed control never exceeds the card; truncate
  the visible selected text; the full option text stays in the open dropdown +
  `title`. Match the existing component patterns.
- [x] 5.2 Playwright no-horizontal-overflow pin on the Agent runtime pane:
  `scrollWidth ≤ clientWidth` at a narrow viewport (the screenshot's failure
  case — a long model name — must not overflow).

## 6. Sticky save (item 5)

- [x] 6.1 Add the sticky action bar (`Settings.tsx`): `position: sticky;
  bottom: 0` within the settings page scroll flow — ALWAYS visible regardless
  of scroll, on EVERY section. Carry ONE Save (`settings-save` testid preserved;
  disabled when the active section has no changed drafts) + Cancel
  (`settings-cancel` preserved). Section-aware save: registry items → one
  `PUT /api/settings/{key}` per changed item (one `config_changed` per key;
  partial failures stand); Stage prompts → one `PUT /api/prompts/{stage}` per
  changed stage (no `config_changed`). Cancel discards the active section's
  drafts, no requests.
- [x] 6.2 Remove the per-pane footer Save/Cancel (L1090-1113) — the bar replaces
  it. Remove the Stage prompts pane's per-row Saves (`stage-prompt-save-*`) —
  its edits fold into the bar. Restore default stays PER-ROW (behind its
  confirmation, task 3.2). Reload-after-write + shared toast + thin-client
  props + deep-link "selection survives a save": unchanged.
- [x] 6.3 Playwright: the bar is visible at the top AND bottom of a long pane's
  scroll (always in viewport); Save commits the active section (registry: one
  PUT per changed item + `config_changed`; prompts: one PUT per changed stage,
  no event); Cancel discards; partial failure stands + toasts; the prompts pane
  saves through the bar (no per-row Save remains).

## 7. GLOSSARY + docs

- [x] 7.1 GLOSSARY (ADD-only — two entries, NO in-place re-anchors; verified no
  existing entry goes stale): ADD **"Prompt variables"** (the three tokens +
  categories + passthrough + the pane reference) and **"Destructive action
  confirmation"** (the binding doctrine + the DeleteControl canonical instance +
  the settings instances). Same-change discipline (GLOSSARY L84).
- [x] 7.2 E-gate verification: confirm `docs/parity-matrix.md` +
  `docs/AGENT_API.md` are UNCHANGED (no endpoint/scope/event delta) — the
  `parity_matrix_coverage.rs` E-gate stays green. If ANY HTTP surface drifted,
  STOP and add the same-change parity rows (do not proceed).

## 8. Gates

- [x] 8.1 `cargo fmt` + `cargo clippy --all-targets` clean; `cargo test --all`
  green (incl. `parity_matrix_coverage`).
- [x] 8.2 `npm run types:check` + `npm run check` + `npm run build` clean
  (e2e serves from `public/build` — build before Playwright).
- [x] 8.3 Playwright spawn-off green (the new/updated specs + no regression);
  strays 0/0 before AND after (herdr `KB-*` tabs + OpenCode `KB-*` alive
  sessions).
- [x] 8.4 `openspec validate --all --strict` green (13/13 — 10 main specs + 3
  active changes).
- [x] 8.5 No live agents spawned; dev :8000 + live_spawn gate untouched during
  gates; scheduler sweep OFF. Post-landing (builder lane, after the coordinator's
  commit): rebuild + redeploy dev :8000 per the standing restart pattern +
  verify endpoints 200.

## 9. Save-behaviour unification (owner directive 2026-12-29)

The owner's dark-mode directive reverses §6's sticky save (see design.md "Save-
behaviour unification"). FRONTEND-ONLY (resources/js) — the PUT/DELETE/prompts
endpoints already exist; ZERO src/ Rust, E-gate OUT, cargo NOT required.

- [x] 9.1 Rework the Settings.tsx save flow: REMOVE the sticky Save/Cancel bar
  (§6's bar + its `settings-save`/`settings-cancel` testids); selects/toggles fire
  ONE `PUT /api/settings/{key}` on change (one `config_changed` per changed key);
  text inputs debounce (~1s idle) → one PUT per field; the row reflects its saved
  value in place (no full-page reload per change).
- [x] 9.2 Route the Appearance pane's theme SELECT through the optimistic
  `lib/theme.ts` path (shared with the board/header toggle) so the theme applies
  WITHOUT a Save click or manual refresh (revert + surfaced error on failure).
- [x] 9.3 Per-field status indicator (GREEN = saved / RED = failed + the API's
  message) on every config row AND every stage-prompt row; a failed save keeps the
  field's value for correction; the indicator settles/clears after success. Clear
  override (already immediate) reports through the same channel.
- [x] 9.4 Rework the e2e pins: `settings.spec.ts` (~10 `settings-save` clicks +
  2 `settings-cancel`) → immediate/debounced-save assertions (PUT-on-change,
  debounce-after-idle, per-field feedback); `design-system.spec.ts:223`
  ("disabled sticky Save visible in BOTH themes") → replace with the per-field
  feedback visibility pin (the bar is gone). PRESERVE `settings.spec.ts:46`
  (heading 'Kanbyte', D9 §9) + the design-system h1 pin.
- [x] 9.5 GLOSSARY.md: APPEND dated SUPERSESSION NOTEs (add-only, NO deletes) to
  the FOUR load-bearing entries — "Draft-then-save", "Settings row layout" (the
  Cancel/Save-footer clause), "Prompts section" ("Edits save through the sticky
  bar"), "Design system" (the sticky-save-bar primary-action instance — the
  FOCUS_RING standard itself survives) — PLUS three incidental entries the
  spec-reviewer recommends annotating in the SAME pass (non-gating): "Section
  pane" (:197 footer-action-row), "Switch" (:262 "rides Save"), "section deep
  link" (:230 router.reload-on-save).
- [x] 9.6 Gates: `npm run types:check` + `npm run check` + `npm run build` clean;
  Playwright spawn-off green (the reworked settings + design-system specs, no
  regression); strays 0/0 before AND after; no live agents spawned (dev :8000 +
  live_spawn gate untouched; scheduler sweep OFF); `openspec validate --all
  --strict` 17/17.

## 10. Save-feedback fade (owner directive 2026-12-29 — cycle 2)

The owner's follow-up directive RESOLVES the save-behaviour open item "whether
the per-field indicator should auto-clear after success or persist until the next
change" (design.md): SUCCESS feedback fades out and auto-dismisses ~3s after it
lands; ERROR feedback is the exception — it MUST STAY (no fade, no timer) until
the field's next save lands. This OVERRIDES §9.3's "the indicator settles/clears
after success" reading and the builder's recorded "persists until the field's
next edit — no clearance timer; a failed field's red clears on the correction
attempt" decision (Settings.tsx FieldStatus/SaveStatus comments). §9.3 stays
untouched as the historical record (the §9-reverses-§6 pattern). FRONTEND-ONLY
(resources/js) — zero src/, E-gate OUT, cargo NOT required.

- [x] 10.1 Implement the indicator lifecycle in Settings.tsx: GREEN "Saved" fades
  out and unmounts ~3s after landing (timer → fade → remove; the config rows AND
  the stage-prompt rows — one `SaveStatus` component). RED persists — no timer,
  no fade, and NO clear-on-edit: the current `clearStatus` calls
  (`onImmediateSave` :1472, `onDebouncedSave` :1485, the prompt-flow equivalents
  :1538/:1563) clear the FAILED state on the correction attempt — reverse that:
  red survives the edit until the next save outcome replaces it (success → green
  → fades ~3s; failure → the new API message → persists). Update the
  recorded-decision comments (Settings.tsx:120-125, :1392-1394) to the owner's
  rule. Whether an intermediate edit clears a still-visible GREEN early is the
  builder's call (the ~3s dismissal is the pinned observable).
- [x] 10.2 E2E legs: ADD a fade leg (after a successful save the indicator
  DETACHES after the ~3s window — pin `toHaveCount(0)` / `not.toBeAttached()`;
  Playwright counts an `opacity:0` element as VISIBLE, so a visibility-only pin
  would NOT prove dismissal) + a persistence leg (a failed field's red is still
  present past the 3s window AND survives an edit, until the next save replaces
  it). The existing immediate `Saved` pins (settings.spec.ts:165/:249/:397/:438/
  :854, design-system.spec.ts:247-254 incl. the per-theme colour check) assert
  within the window — unchanged; verify no flake.
- [x] 10.3 Gates: `npm run types:check` + `npm run check` + `npm run build`
  clean; Playwright spawn-off green (the reworked legs, no regression); strays
  0/0 before AND after; no live agents spawned (dev :8000 + live_spawn gate
  untouched; scheduler sweep OFF); `openspec validate --all --strict` green
  (18/18 — the fold adds no change dir).

## Promotion note (for the coordinator)

STRICT promotion order: `redesign-single-ticket-lifecycle` FIRST →
`add-stage-prompt-files` SECOND → THIS change THIRD (its stage-prompts deltas
stack on add-stage-prompt-files' unpromoted requirements; the probe-verified
validate-green holds, and the order guarantees archive legality). Never promote
unprompted (owner-gated milestone).