# Tasks — establish-design-system-and-ui-consistency

Phased; each phase lands with its tests green. Standing rules throughout: no
live agents as a side effect of any test (Playwright spawn-off; hermetic herdr);
strays 0/0 before AND after every run; D1 isolation for any test-generated code;
the repo is read-only to testing; forward-only migrations (NONE — presentation-
only; verify); `serve` does NOT auto-migrate. Reviewer adjudications on D1–D8
(design.md) govern the form choices below — the tasks assume the RECOMMENDED
options (ONE change, `ui/` component set, semantic tokens, unified ConfirmPopup,
boolean + theme switches, primary-blue save, presentation-only); if the reviewer
rules otherwise, the affected tasks adjust per design.md. **Presentation-only
(D8): no behaviour change — if a refactor would change WHEN an action fires or
WHAT it sends, STOP + flag (scope creep).**

## 1. Design tokens + semantic colour system (D2/D6)

- [x] 1.1 `resources/css/app.css` `@theme` block: add the SEMANTIC COLOUR TOKENS
  — primary (save/CTA), danger/destructive, success/go, warning, info — each
  with explicit LIGHT + DARK values (the proposed palette in design.md D2:
  primary blue / danger red / success green / warning amber / info sky, over the
  PRESERVED zinc neutral base). Choose the Tailwind v4 mechanism (theme colours
  with `dark:` variants, or CSS custom properties flipping under `.dark`) — the
  CONTRACT: every token has both themes; every element consumes tokens.
- [x] 1.2 Verify the dark-mode wiring (`@custom-variant dark (&:where(.dark,
  .dark *))` — class-based) is intact + the tokens resolve in both themes (a
  smoke check: a token-coloured element renders correctly light + dark).
- [x] 1.3 Establish the shared non-colour tokens: the consistent border-radius
  (`rounded`/`rounded-lg`), spacing, type scale, + the FOCUS-VISIBLE ring
  treatment (the sticky save bar's `focus-visible:outline-2` becomes the system
  ring). Record them as the system's spacing/type/radius/focus standards.

## 2. Core `ui/` components (D1)

- [x] 2.1 Create `resources/js/components/ui/` with the PRESENTATIONAL
  primitives: **Button** (variants `primary`/`secondary`/`destructive`/`ghost`/
  `success`?; sizes `sm`/`md`; `disabled`, `pending` loading-label, optional
  icon), **Switch** (`role="switch"`, `aria-checked`, keyboard Space/Enter,
  accessible label, both themes, optional icon), **TextInput / TextArea**
  (consistent border/bg/focus/disabled + an ERROR state — new), **SelectInput**
  (consistent select + focus), **ConfirmPopup** (the unified destructive-
  confirmation pattern: heading + what-destroyed + no-undo + Cancel + destructive
  confirm; dismiss = no call/no event), **Badge**, **Card**. All consume the
  tokens (D2); all have both themes (D6).
- [x] 2.2 `ActionButton` keeps its endpoint logic (one click → parity endpoint →
  reload) but renders via the Button primitive (its `green` tone → `success`,
  `red` → `destructive`, `default` → `secondary`). The behavior wrapper stays
  thin-client (decision 9 — no client-side logic beyond the existing call).
- [x] 2.3 Standardize **Toast** (ActionToasts already shares one channel —
  standardize its visual treatment to the tokens; no behaviour change).
- [x] 2.4 Unit/component tests (hermetic): each `ui/` primitive renders in both
  themes; the Switch is keyboard-operable + exposes `aria-checked`; the Button
  variants render the right token classes; the ConfirmPopup dismiss makes no
  call (the doctrine). (Match the existing component-test pattern.)

## 3. Destructive consistency + universal confirmation (D3/R4)

- [x] 3.1 **Unify the THREE confirmation forms into ConfirmPopup**: the board
  red-X (DeleteControl), the Settings DestructiveConfirm (Restore default, Clear
  override), AND the AgentRemove inline two-step ALL adopt the ONE ConfirmPopup
  pattern (heading + what-destroyed + no-undo + Cancel + destructive confirm;
  dismiss = no call/no event). The AgentRemove inline form becomes a popup (the
  owner's "warning dialogs when clicked" — one dialog everywhere).
- [x] 3.2 **ONE destructive treatment** across ALL destructive controls: the
  Button `destructive` variant (one red scale — solid for confirms, red text/
  ghost for triggers). Replace the THREE current red treatments (solid `bg-red-
  600`, outline `border-red-300 text-red-600`, icon `text-red-500`) with the one
  treatment. "All destructive buttons look the same."
- [x] 3.3 **Dialog-coverage audit**: enumerate EVERY destructive action in the
  app (red-X delete, Restore default, Clear override, Agent Remove, + any
  missed) + verify EACH has a ConfirmPopup before acting. (Audit finding: the
  AgentRemove was the outlier — inline, now a popup. Verify no OTHER destructive
  action lacks a dialog.) The binding doctrine (what-destroyed + no-undo +
  Cancel; dismiss inert) holds for all.
- [x] 3.4 Hermetic tests: each destructive surface opens its ConfirmPopup; the
  confirm fires the endpoint; dismiss (Cancel/outside/Escape) makes NO call +
  emits NO event (the doctrine, re-pinned for the unified pattern); the
  destructive treatment is consistent (the Button `destructive` variant).

## 4. On/off → switches (D4/R6)

- [x] 4.1 **D4a (core): boolean settings → Switch.** Replace the
  `selectOptionsFor` boolean branch (`Settings.tsx:117` → `['true','false']`)
  with the Switch control for `type === 'boolean'` items (e.g. `live_spawn`).
  The SETTING is unchanged (same key, same `PUT /api/settings/{key}` on Save —
  only the control changes). The Switch: `role="switch"`, `aria-checked` = the
  boolean, keyboard-operable, accessible label, both themes.
- [x] 4.2 **`live_spawn` gate caution**: the switch RENDERS the gate's state —
  it must NOT imply flipping it, auto-toggle, or change the default (false). The
  owner flips it deliberately. (The switch is a clearer control for the SAME
  setting — verify the gate stays false + the switch does not auto-toggle.)
- [x] 4.3 **D4b (FORK — per the reviewer's ruling): the theme toggle.** IF
  convert (recommended): replace the `aria-pressed` icon button (Board :143-152,
  Settings :1498-1508) with the Switch (`role="switch"`, `aria-checked` = dark,
  sun/moon icon as the visual affordance, "Dark theme" label), keeping the SAME
  `PUT /api/settings/theme` optimistic write (revert + toast on failure —
  lib/theme). IF keep (alternative): leave the icon button; scope the switch
  requirement to booleans only. (The reviewer's ruling governs; the spec deltas
  carry the MODIFIEDs per design.md D4b.) **SUPERSEDED by the owner's D4b
  reversal (2026-12-27): the convert branch shipped (`a7bddbf`), the owner tested
  + reversed — the theme toggle REVERTS to the icon button; see design.md D4b +
  section 9A.**
- [x] 4.4 Hermetic/component tests: a boolean setting renders as a Switch; the
  Switch is keyboard-operable + exposes `aria-checked`; the gate switch does not
  auto-toggle; (IF D4b convert) the theme Switch flips the theme + persists +
  exposes `aria-checked`. **(The D4b-convert theme tests are SUPERSEDED by the
  owner's reversal — section 9A reverts the theme toggle to `aria-pressed`; the
  boolean-switch tests STAND.)**

## 5. Apply across pages (D1/D5/R1/R3/R7)

- [x] 5.1 **Board.tsx**: adopt the Button primitives (theme toggle per D4b,
  settings gear, the New Brief trigger → primary); the Live indicator + header
  order are UNCHANGED (pinned — board-ui R "Board header control order"; the
  design system is additive to the order). Cards (TicketCard/BoardColumn) adopt
  the Card/Badge primitives. **(The theme-toggle conversion is SUPERSEDED by the
  owner's D4b reversal — it reverts to the icon button; see section 9A. The
  settings gear + New Brief trigger → primary STAND.)**
- [x] 5.2 **Settings.tsx**: every row control adopts the primitives (TextInput/
  TextArea/SelectInput/Switch/Button); the sticky save bar's **Save → primary
  colour** (D5), Cancel → neutral/ghost; the registry pane (AgentRow/AddAgentForm)
  adopts Button/Badge/Card + the ConfirmPopup (AgentRemove); the Prompts pane
  (StagePromptRow) adopts the primitives (its model selector + Save stay — the
  stage-models work is preserved); the DestructiveConfirm instances (Restore,
  Clear override) adopt the unified ConfirmPopup.
- [x] 5.3 **Setup.tsx**: adopt the primitives (inputs, buttons → primary; the
  amber warning banners stay warning-amber — already semantic).
- [x] 5.4 **Error.tsx (R3 fix)**: replace the hardcoded hex (`#1b1b18`/`#706f6c`
  /`bg-white`, NO dark variants) with the token system — light + dark. The error
  page is no longer light-only.
- [x] 5.5 Verify NO page is light-only after the sweep (the Error page was the
  known gap — D6); every element has explicit light + dark values.

## 6. Apply across components (D1/R1)

- [x] 6.1 Adopt the primitives across the remaining `board/` components:
  LaunchControl (its `<select>` + buttons), TodoRow (10 buttons — the
  pause/message controls), HistoryDropdown, AssignControl (its `<select>`),
  TagFilter, NewBriefDialog + PromptDialog (the dialog shells + Buttons),
  AgentAvatar, icons (unchanged — they're SVG primitives). Behaviour unchanged
  (thin-client decision 9 — D8).
- [x] 6.2 Eliminate the ad-hoc className strings: sweep every page + component
  for one-off button/input/select/badge/card classes + replace with the
  primitives/tokens. (The class survey: Settings 116, Setup 54, TodoRow 44,
  LaunchControl 21, HistoryDropdown 19 … sites.) Verify NO ad-hoc destructive/
  primary/button classes remain (the consistency goal).
- [x] 6.3 Standardize the pending/disabled/focus states across all async buttons
  (the Button `pending` prop + the system focus ring + consistent `disabled`
  treatment) — H1 (visibility of system status) + H4.

## 7. GLOSSARY + verification (R1/R2)

- [x] 7.1 GLOSSARY (ADD-only — no in-place re-anchors): ADD **"Design system"**
  (the token + component system, the HCI grounding, the destructive/switch/
  primary standards) + component-term entries (**Switch**, **ConfirmPopup**, the
  destructive treatment) per the add-only discipline. The existing "Red X /
  delete" + "Red X delete with confirmation" entries stay accurate (their
  behaviour is unchanged — only the visual unifies).
- [x] 7.2 **E-gate verification (OUT — confirm)**: verify NO endpoint/wire-shape/
  scope/event change (presentation-only — D8); `docs/parity-matrix.md` +
  `docs/AGENT_API.md` untouched; `tests/parity_matrix_coverage.rs` green (no new
  route → tally unchanged). If ANY surface drifted (it should NOT — switches set
  the same settings via the same endpoints), STOP + add the parity rows.
- [x] 7.3 HCI-mapping verification: confirm the visual decisions cite the
  heuristics (design.md's mapping table is the record; the spec requirement
  cites it). The owner's reasoning is ON RECORD.

## 8. Gates

- [x] 8.1 `cargo fmt` + `cargo clippy --all-targets` clean; `cargo test --all`
  green (incl. the new component/switch/destructive tests + `parity_matrix_
  coverage` — unchanged).
- [x] 8.2 `npm run types:check` + `npm run check` + `npm run build` clean (e2e
  serves from `public/build` — build before Playwright).
- [x] 8.3 Playwright spawn-off green (the updated specs + no regression — the
  e2e pins that reference the old controls (aria-pressed theme toggle, boolean
  selects) update per the control changes); strays 0/0 before AND after (herdr
  `KB-*` tabs + OpenCode `KB-*` alive sessions). **(The theme-toggle pins
  (aria-pressed → aria-checked) are SUPERSEDED by the owner's D4b reversal —
  section 9A reverts them to `aria-pressed`; the boolean-select → switch pins
  STAND.)**
- [x] 8.4 `openspec validate --all --strict` green (15 items — 10 main specs + 5
  active changes; the NEW `design-system` capability adds one).
- [x] 8.5 No live agents spawned; dev :8000 + live_spawn gate untouched during
  gates; scheduler sweep OFF. Post-landing (builder lane, after the coordinator's
  commit): rebuild + redeploy dev :8000 per the standing restart pattern
  (`pgrep -x kanbyte` → `kill <pid>` → `setsid nohup env SERVER_HOST=0.0.0.0
  ./target/debug/kanbyte serve`) — REBUILD REQUIRED (the CSS/JS assets change;
  `npm run build` + the binary serve the new bundle) + verify endpoints 200 +
  `migrate --force` no-op (no new migration).

## 9. Post-landing owner-feedback fixes (2026-12-27 — one correction round, one builder cycle)

Two owner reports arrived after `a7bddbf` shipped; NEITHER is a spec error (the
package shipped exactly as green-lit) — both are post-testing UX rulings/
refinements. This is ONE correction round: the reviewer green-lights the combined
revision; the builder implements BOTH items; the coordinator gates + commits.

### 9A — D4b REVERT: the theme toggle returns to the icon button

The owner tested the converted theme toggle and REVERSED, verbatim: "theme
button in the top nav needs to be chnaged back to what it was before." The
switch requirement scopes to BOOLEAN settings only; the theme toggle returns to
the pre-`a7bddbf` icon-button contract (design.md D4b — the reviewer's
pre-specified fallback executing). The Switch component STAYS (boolean rows,
D4a unaffected).

- [ ] 9.1 **Board.tsx**: revert the theme toggle to the icon-button contract —
  a real `<button type="button">` with SunIcon/MoonIcon (the icon shows the
  TARGET: sun → light, moon → dark), conditional `aria-label`/`title` ('Switch
  to light theme' / 'Switch to dark theme'), `aria-pressed={isDark}` (aria-
  pressed IS the dark state — the main board-ui spec's assistive-tech wording),
  `onClick={toggle}` (the optimistic `PUT /api/settings/theme` via lib/theme;
  revert + toast on failure). The icon-button may consume the token system's
  icon-button treatment if one exists (class-swap discipline); the BEHAVIOR +
  a11y contract is what returns. The header control order + the Live indicator
  stay pinned (UNCHANGED).
- [ ] 9.2 **Settings.tsx**: the SAME icon-button contract verbatim (the "the
  board's contract verbatim" pattern), plus `data-testid="settings-theme-toggle"`.
  The Appearance pane's theme ROW is untouched (choice-type select, never a
  switch). The boolean-row Switches STAY (D4a).
- [ ] 9.3 **e2e pins**: revert the theme-toggle pins — `settings.spec.ts` (the
  theme toggle's `aria-checked` → `aria-pressed`; the conditional theme flip
  returns to the icon-button contract) + `design-system.spec.ts` (any theme
  assertions revert/adjust). The BOOLEAN-switch pins STAY (D4a unaffected).
- [ ] 9.4 **GLOSSARY** (add-only): the "Switch" entry (L259) currently says
  Switch is adopted for "the boolean settings … AND both theme toggles" — after
  the revert the theme toggle is NOT a switch. Correct it via the supersession-
  note pattern (the entry stays as the historical record; add a note that the
  theme toggle reverted to the icon button per the owner's D4b reversal). The
  "Design system" / "ConfirmPopup" / "Destructive treatment" entries do NOT pin
  the theme toggle (verified) — no change needed there.

### 9B — disabled-Save legibility (dark mode)

The owner (dark theme), verbatim: "I cnanot see a save button in setting at all
now, and nothing will save." Diagnosis (coordinator, headless against live dev
:8000): the app is FUNCTIONALLY correct (the sticky bar renders; the
disabled-until-`hasChanges` behaviour is pre-existing), but the DISABLED primary
Save renders blue-500 @ opacity-50 over the zinc-900/95 bar — a dim blue that
reads as near-absent on a dark background. Because settings are draft-then-save,
a missed Save = "nothing will save". (design.md D9.)

- [ ] 9.5 **Button primitive disabled treatment** (design.md D9 — reviewer-
  adjudicated mechanism (a) via (c)'s token vehicle): ONE disabled treatment
  system-wide, visibly present in BOTH themes — the enabled primary stays blue
  (D5 stands); the disabled primary must NEVER read as absent (H1 + H6). A
  `primary-disabled` token (muted blue, explicit light + dark values) REPLACES
  `disabled:opacity-50` for the primary variant — FULL opacity eliminates the
  transparency blend that read as absent on the dark bar; the muted fill still
  signals "disabled." Apply system-wide (the opacity-50 problem affects every
  saturated variant on dark); (b) raise-opacity is REJECTED (weaker partial fix
  + fractures consistency). The muted fill must stay distinguishable from the
  enabled primary AND legible against the bar in each theme.
- [ ] 9.6 **Verify the sticky bar's Save in BOTH themes** (light + dark): the
  disabled Save is visibly present (its fill reads against the bar in each
  theme); e2e pin if cheap (e.g. the disabled Save's computed background differs
  from the bar background in dark mode). No requirement-text change — a design
  detail under "One component system".

### 9C — gates (shared)

- [ ] 9.7 `npm run types:check` + `npm run check` + `npm run build` clean;
  targeted Playwright (design-system + settings + controls) green;
  `openspec validate --all --strict` green; strays 0/0 before AND after. Cargo
  NOT required (zero Rust files — presentation-only; verify the diff has no
  `.rs`). No live agents; dev :8000 + live_spawn gate untouched; sweep OFF.
  Post-landing close-out is the builder lane (frontend-only: the gates' npm
  build refreshes public/build; NO restart needed — verify endpoints 200).

## Promotion note (for the coordinator)

STRICT promotion order: `redesign-single-ticket-lifecycle` FIRST →
`add-stage-prompt-files` SECOND → `refine-settings-ux-and-prompt-variables`
THIRD → `refine-settings-prompts-and-stage-models` FOURTH → THIS change FIFTH
(its settings MODIFIEDs target PROMOTED main requirements — clean — and are
DISTINCT from the stage-models delta's settings requirements; the `design-system`
capability is ADDED-only; the board-ui delta DROPPED per the owner's D4b
reversal). Never promote unprompted (owner-gated milestone).