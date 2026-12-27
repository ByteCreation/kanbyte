# Tasks — refine-settings-discoverability-and-legibility

## 1. Action bar: bottom → top (discoverability)

- [ ] 1.1 Move the sticky action bar (Settings.tsx:1568-1585) from `sticky bottom-0`
  to the TOP — the reviewer CONFIRMED sticky-TOP (`sticky top-0`, preserving the
  "always visible regardless of scroll" contract) + CONTENT-AREA placement (right
  of the section nav; full-width is an owner-testable alternative). Place it under
  the page header ("menu bar": brand + Live + "Settings" + theme toggle +
  close-X).
- [ ] 1.2 Adjust the bar's border treatment for the top placement (the current
  `border-t` becomes `border-b` — the bar's edge faces the content below it;
  builder verifies both themes).
- [ ] 1.3 Verify the D9 disabled-Save treatment (muted chip) + the theme icon
  toggle are NOT touched (LANDED — must not regress); the `settings-cancel` /
  `settings-save` testids + the `disabled={!hasChanges}` contract are unchanged.
- [ ] 1.4 Update the e2e comment (settings.spec.ts:1277 "sticky bottom" → the
  new placement); the :1285 visibility test (`toBeInViewport` at both scroll
  extremes) SURVIVES (placement-agnostic); design-system.spec.ts:229
  backgroundColor pin SURVIVES (testid unchanged).

## 2. Destructive triggers: button-shaped treatment (legibility)

- [ ] 2.1 Change the ConfirmPopup text-trigger treatment (ConfirmPopup.tsx:113-115
  — renders `<Button variant="ghost" danger>`) to an ACTUAL button shape per the
  reviewer's D2 ruling + R1 correction. **R1 NOTE (load-bearing)**:
  `variant="secondary" danger` is a NO-OP — Button.tsx:125 collapses ghost AND
  secondary into the borderless DANGER_GHOST when `danger` is true (identical to
  the current text-link). The fix must add an explicit border and/or fill:
  (preferred) a ConfirmPopup-LOCAL className on the trigger Button (e.g.
  `border border-danger-text/40`, or a danger-soft fill + border), conditional on
  labelled/text mode so the icon-mode red-X stays compact; OR a global
  DANGER_GHOST border change (verify no unintended ghost/secondary-danger surface
  regresses). Exact classes = the builder's; CONSTRAINT = button shape + red
  signal + legible in BOTH themes (light + dark). ONE ConfirmPopup primitive
  change covers both text triggers.
- [ ] 2.2 Verify BOTH text triggers get the treatment (Restore default
  Settings.tsx:828 + Clear override Settings.tsx:335 — they share the ConfirmPopup
  `triggerLabel` mode, so ONE primitive change covers both). The destructive
  SEMANTICS stay: the trigger opens the confirm; the confirm stays the solid red
  fill (D3's one-red-scale holds).
- [ ] 2.3 Icon-trigger scoping (per the reviewer's D2 ruling): the board red-X
  (DeleteControl.tsx:45, `triggerIcon` mode) — confirm it is UNAFFECTED
  (RECOMMENDATION: scope to text triggers; the icon trigger is a distinct compact
  mode) OR intentionally aligned (reviewer's call). Verify no regression.
- [ ] 2.4 Button.tsx comment hygiene: update the variant comment (Button.tsx:14-16
  "red text/ghost for triggers") to reflect the button-shaped trigger treatment
  (code-comment class).
- [ ] 2.5 e2e: the trigger behavior pins (Restore default / Clear override
  confirmation opens, dismissal inert, failure toast — settings.spec.ts:1033+)
  SURVIVE (the treatment change is visual; the behavior contract is unchanged).
  Add an appearance pin "if cheap" (the trigger has a border / reads as a button).

## 3. Filter-match highlight: stronger + bordered

- [ ] 3.1 Strengthen the matched-row highlight (Settings.tsx:235 registry + :768
  Prompts — ONE shared treatment): add a highlight-coloured BORDER (the owner's
  suggestion — amber, light + dark) + a STRONGER fill so the match reads as
  prominently as the nav highlight. Per the reviewer's D3 ruling (RECOMMENDATION:
  amber-400/500 border + a stronger amber fill; the DARK variant must actually
  read — replace the too-subtle `amber-950/30`). Token-coherent (the amber/warning
  palette). Builder implements the exact values + verifies both themes.
- [ ] 3.2 Keep the `data-match={filtering ? 'true' : undefined}` attribute
  UNCHANGED (the e2e filter pin settings.spec.ts:264 asserts the attribute — it
  must survive). Only the className changes.
- [ ] 3.3 Verify the nav-vs-content parity intent (the content match reads as
  prominently as the nav highlight — the design intent the owner named).
- [x] 3.4 (RESOLVED by the reviewer's D3 verdict) prominence-pin MODIFIED: NOT
  needed — the reviewer CONFIRMED design-level only (the filter requirement, main
  settings :333/:338, pins EXISTENCE "with the match highlighted"; prominence is
  treatment). No requirement change. Optional "if cheap" e2e visibility pin at the
  builder's discretion.

## 4. Switch restyle: off the iOS pill (visual consistency)

- [ ] 4.1 Restyle the Switch primitive (Switch.tsx) per the reviewer's CONFIRMED
  D7 ruling — a `rounded` BORDERED rounded-rect track echoing the FIELD_BASE
  vocabulary (`border border-zinc-300 dark:border-zinc-700`), replacing the
  borderless `rounded-full` iOS pill; on = `bg-primary`, off = zinc neutral
  PRESERVED (the owner's complaint is the SHAPE, not the colour semantics). NOT
  the pill; matches the app's bordered control language. Builder implements the
  exact radius/knob shape/sizes + verifies BOTH themes (the owner named light &
  dark).
- [ ] 4.2 PRESERVE the FULL a11y contract UNCHANGED: `role="switch"`,
  `aria-checked` carries the state, keyboard-operable (real button, Space/Enter),
  accessible label (the `label` prop — the state rides aria-checked, not the
  name), focus-visible ring, not-a-true/false-select. The draft behaviour
  (D8 — presentational, caller owns state) + the setting/endpoint (same key, same
  PUT) are untouched; the live_spawn gate's no-auto-toggle contract (behaviour)
  is untouched.
- [ ] 4.3 Verify the ONE render site (Settings.tsx:262 — the generic boolean
  registry row) picks up the new treatment for ALL boolean rows (live_spawn,
  High thinking, …) — no per-caller changes needed (the primitive change is
  universal). The theme toggle (D4b icon button) is a DIFFERENT control — NOT
  touched.
- [ ] 4.4 e2e: the role + aria-checked pins (settings.spec.ts:220-222, :492)
  SURVIVE (the a11y contract is unchanged; NO pill/track-class pins exist —
  nothing to update). Add an appearance pin "if cheap" (the switch is bordered /
  not the pill — e.g. a computed-style border check).
- [ ] 4.5 (OPTIONAL, per the reviewer's D7 ruling) IF the app-consistent
  treatment is pinned in the requirement: MODIFY the "On/off controls render as
  switches" requirement (stacks on design-system — D5 mechanics). IF design-level
  only: no requirement change.

## 5. Spec delta + GLOSSARY

- [ ] 5.1 Spec delta (per the reviewer's D5 ruling): MODIFIED on the design-system
  "Destructive actions — one treatment, universal confirmation" requirement — the
  trigger clause "red text/ghost for triggers" → a button-shaped danger treatment
  (the red destructive signal + the solid-red confirm UNCHANGED). Stacks on
  design-system (promotes after it). [OR the reviewer's alternative structure.]
  [+ the OPTIONAL Switch-treatment MODIFIED per the D7 ruling, IF the reviewer
  pins it — it stacks on design-system the same way.]
- [ ] 5.2 GLOSSARY: append a SUPERSESSION NOTE to the "Destructive treatment"
  entry (:264) — the trigger treatment evolves to button-shaped (the red signal +
  the solid-red confirm unchanged; only the trigger's button-legibility evolves).
  Add-only (no deletions).
- [x] 5.3 (RESOLVED by the reviewer's D7 ruling) Switch-treatment pin: NOT taken —
  the reviewer ruled design-level only (the Switch requirement pins the a11y/
  behaviour contract; the visual shape is implementation-only — pinning "app-
  consistent treatment" would be over-specification). No requirement change. (The
  filter prominence is likewise ruled OUT — design-level only, per 3.4.)

## 6. Gates

- [ ] 6.1 `npm run types:check` + `npm run check` + `npm run build` clean
  (FRONTEND-ONLY — no .rs touched; cargo NOT required). `npm run build` refreshes
  `public/build` (e2e serves from it — build before Playwright).
- [ ] 6.2 Playwright spawn-off green (the updated filter pins + trigger
  appearance + the Switch appearance + the action-bar visibility test surviving
  the move + no regression — the role/aria-checked Switch pins SURVIVE the
  restyle); strays 0/0 before AND after.
- [ ] 6.3 The D9 disabled-Save treatment + the theme icon toggle verified NOT
  regressed (LANDED — the design-system §9 round).
- [ ] 6.4 `openspec validate --all --strict` green (17 items — 10 main specs + 7
  active changes; this change adds one). The design-system-stacking MODIFIED
  emits the expected archive-sequencing INFO (design-system spec not yet in main)
  — the same class as the repo's existing INFO lines, NOT an error.
- [ ] 6.5 No live agents spawned; dev :8000 (PID 2584145) + live_spawn gate
  untouched during gates; scheduler sweep OFF.

## Promotion note (for the coordinator)

STRICT promotion order: `redesign-single-ticket-lifecycle` FIRST →
`add-stage-prompt-files` SECOND → `refine-settings-ux-and-prompt-variables`
THIRD → `refine-settings-prompts-and-stage-models` FOURTH →
`establish-design-system-and-ui-consistency` FIFTH → `normalize-brand-name-and-add-logo`
SIXTH → THIS change SEVENTH. THIS stacks on design-system (the MODIFIED targets
its requirement — promotes after it; same for the OPTIONAL Switch-treatment
MODIFIED if the reviewer pins it). Never promote unprompted (owner-gated
milestone).