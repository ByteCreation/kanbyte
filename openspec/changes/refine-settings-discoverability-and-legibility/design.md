# Design — refine-settings-discoverability-and-legibility

## Grounding (read-verified against the current tree, HEAD 3231548; re-verified by
## the SPEC-REVIEWER at HEAD 4f71143 — one openspec-only commit ahead touching only
## the branding design.md, no grounded file, so the grounding stands)

- **Sticky action bar** (Settings.tsx:1568-1585): ONE bar
  (`data-testid="settings-action-bar"`), className
  `sticky bottom-0 z-10 ... border-t border-zinc-200 bg-white/95 ... dark:bg-zinc-900/95`,
  holding Cancel (`variant="ghost"`, testid `settings-cancel`) + Save
  (`variant="primary"`, `disabled={!hasChanges}`, testid `settings-save`).
  Renders on EVERY section; replaces the per-pane footer.
- **The "always visible" contract is placement-AGNOSTIC.** The refine-ux delta
  (unpromoted) settings spec:65-66 pins "ONE sticky action bar — always visible
  regardless of scroll" + the scenario "the Save was visible without scrolling."
  "bottom" is NOT in any requirement — it lives only in that delta's design.md
  (:177 "position: sticky; bottom: 0") + tasks.md (:93) + an e2e comment
  (settings.spec.ts:1277 "sticky bottom"). The MAIN settings spec (:314) still
  carries the older "pane footer" text (the implementation is ahead of main —
  promotion is owner-gated).
- **e2e action-bar pins**: settings.spec.ts:1285 asserts `toBeInViewport()` at
  BOTH scroll extremes (placement-agnostic — survives a top move);
  design-system.spec.ts:229 checks the bar's `backgroundColor` (the D9 disabled-Save
  pin — testid-based, survives). NO hard placement pin (no boundingBox/position
  assertion). The :1277 comment ("sticky bottom") is cosmetic.
- **The header ("menu bar")**: the page's TOP header bar — Kanbyte brand
  top-left + Live + "Settings" + theme toggle + close-X as the sole exit
  (Settings.tsx:63 comment). "at the top under the menu bar" = the action bar
  moves below this header.
- **Destructive triggers** — BOTH are ConfirmPopup text triggers
  (`triggerLabel` mode): "Restore default" (Settings.tsx:826-828,
  `POST /api/prompts/{stage}/restore-default`) + "Clear override"
  (Settings.tsx:333-335, `DELETE /api/settings/{key}`, shown when
  `setting.source === 'file'`). ConfirmPopup.tsx:113 renders the trigger as
  `Button variant="ghost" danger` → `DANGER_GHOST = 'text-danger-text hover:bg-danger-soft'`
  (Button.tsx:86) — red text, NO border, NO fill → reads as a TEXT LINK.
- **The trigger treatment IS requirement-pinned**: the design-system delta
  (unpromoted) "Destructive actions — one treatment, universal confirmation"
  (:48) — "solid fill for the confirm act, RED TEXT/GHOST FOR TRIGGERS" — + the
  GLOSSARY "Destructive treatment" entry (:264) "red text/ghost tint (`danger`
  prop) for the destructive TRIGGER". The board red-X (DeleteControl.tsx:45) is
  an ICON trigger (`triggerIcon` mode) — a DIFFERENT mode.
- **Button variants** (Button.tsx:35 + :70-79): `primary | secondary |
  destructive | success | ghost`. `secondary` is the NEUTRAL OUTLINE
  (`border border-zinc-300 text-zinc-700 hover:bg-zinc-100 dark:border-zinc-700
  ...`) — it HAS a border. `ghost` is text/icon, no border. The `danger` prop
  tints ghost/secondary with the red scale (DANGER_GHOST).
- **Filter-match highlight** (Settings.tsx:233-235 registry rows + :766-768
  Prompts rows — ONE shared pattern): `data-match={filtering ? 'true' :
  undefined}` + className `filtering ? 'bg-amber-50 dark:bg-amber-950/30' : ''`.
  The DARK variant (`amber-950/30` — a very dark amber at 30% opacity) is why the
  match "doesn't highlight fully" in the owner's dark mode (the screenshot's
  brownish tint). NO border on the matched row currently. The NAV-side highlight
  (white/bright background on the matched/active section) is much STRONGER — the
  owner compares the two.
- **The filter requirement pins EXISTENCE, not treatment**: main settings spec
  :333 "The settings page SHALL offer a filter input ... that filters the nav and
  pane contents ..." + the scenario :337-338 "... only the matching item(s) and
  their sections remain visible, WITH THE MATCH HIGHLIGHTED." The treatment
  (amber bg, no border, strength) is implementation-only.
- **e2e filter pin**: settings.spec.ts:264 asserts `toHaveAttribute('data-match',
  'true')` — the ATTRIBUTE, not the class. No amber-class pin exists → the
  treatment change survives; the `data-match` attribute must stay.
- **Amber/warning tokens** (app.css:71-74): `--kb-warning: #fbbf24` (amber-400 —
  solid status dot), `--kb-warning-text: #b45309` (amber-700),
  `--kb-warning-soft: #fffbeb` (amber-50 — banner bg). The light filter fill
  (`amber-50`) = the warning-soft token; the DARK variant (`amber-950/30`) is
  NOT a token (a raw Tailwind colour).
- **Switch (the iOS pill)** — Switch.tsx: a `rounded-full` BORDERLESS pill track
  (`relative inline-flex h-5 w-9 ... rounded-full`, :48) + a white round knob
  (`h-4 w-4 ... rounded-full bg-white shadow`, :53) that slides
  (`translate-x-[1.125rem]` on / `translate-x-0.5` off, :54); on = `bg-primary`
  (blue), off = `bg-zinc-200 dark:bg-zinc-700`. The a11y contract (:41-42):
  `role="switch"`, `aria-checked={checked}`, FOCUS_RING. Comments (:15-20):
  "on track is the PRIMARY token (blue ... H6 recognition), the off track is the
  zinc neutral base; the knob is white in both themes." Renders in exactly ONE
  place — Settings.tsx:262 (the boolean registry row) — so the restyle is
  settings-scoped in practice.
- **The Switch visual shape is NOT requirement-pinned**: the design-system
  "On/off controls render as switches" requirement (:66-72) pins the A11Y
  CONTRACT (`role="switch"`, `aria-checked`, keyboard-operable, accessible label,
  both themes, not-a-true/false-select) + the setting/endpoint unchanged + the
  live_spawn-gate no-auto-toggle — NOT the pill/knob/borderless-track shape
  (implementation-only). The "One component system" requirement (:25-31) pins
  "consistent radius, spacing, type, and focus-visible treatment" — the
  `rounded-full` pill arguably DEVIATES from the app's `rounded`/`rounded-lg`
  language.
- **The app's bordered control language** — TextInput FIELD_BASE (:17):
  `rounded border border-zinc-300 bg-white ... dark:border-zinc-700
  dark:bg-zinc-900 ...` (shared by TextInput/TextArea/SelectInput); Button
  secondary is the outline (`border border-zinc-300 ...`). The borderless iOS
  pill is the OUTLIER — the restyle echoes the bordered/rounded field vocabulary.
- **e2e Switch pins** — settings.spec.ts uses `getByRole('switch', { name })`
  (:220, :492) + `getAttribute('aria-checked')` (:221) — ROLE + aria-checked
  pins, NO pill/track-class pins → the restyle survives (the a11y contract is
  unchanged). The theme-toggle pin (:186 "Switch to dark theme") is the D4b
  icon button (a DIFFERENT control — not the Switch).

## D1 — Action bar: bottom → top (placement mechanics)

**RECOMMENDATION: sticky-TOP** (`sticky top-0`, replacing `sticky bottom-0`) —
preserves the "always visible regardless of scroll" contract (the bar stays pinned
in the viewport) while moving it to the prominent top where the owner's eye goes
on load. The owner's complaint is "too easy to miss WHERE it is" → a sticky-top
keeps it always visible AND prominent. **STATIC-TOP** (at the top of the content,
scrolls away) puts it where the eye goes on load but loses "always visible" —
WEAKER (the refine-ux requirement pins "always visible regardless of scroll"; a
static bar would violate it). The owner can override.

**Sub-decision (reviewer/builder): full-width under the header, OR above the
content area only (right of the section nav)?** The current bar spans the content
column (it is inside the pane flow). A sticky-top bar most naturally spans the
CONTENT area (right of the left section nav) — matching the current layout's
column structure — OR the full width under the header. RECOMMENDATION: the bar
sticks to the top of the CONTENT area (right of the nav), preserving the current
column structure + the "always visible" contract; the reviewer/builder adjudicate
the exact placement (the owner said "under the menu bar" — the header — which
suggests full-width, but the nav-column reading is also valid).

**No requirement MODIFIED needed** — "bottom" is not requirement-pinned (the
refine-ux "always visible regardless of scroll" contract is placement-agnostic +
PRESERVED by a sticky-top). The move is a design.md/tasks-level change. (OPTION
for the reviewer: pin the top placement in the requirement for durability — a
MODIFIED on the refine-ux delta, which stacks; NOT recommended — the placement is
an implementation choice fulfilling the owner's directive, and the "always
visible" contract is the durable part.)

**e2e**: the :1285 visibility test survives (toBeInViewport at both extremes —
true for sticky-top); the :1277 "sticky bottom" comment updates (cosmetic); the
design-system.spec.ts:229 backgroundColor pin survives (testid unchanged). The
D9 disabled-Save treatment (muted chip) + the theme toggle are NOT touched.

## D2 — Destructive triggers: button-shaped treatment

**THE FIX**: the trigger (ConfirmPopup `triggerLabel` mode) gets a BUTTON-SHAPED
treatment — it must READ as a clickable button while keeping the red destructive
signal + the D3 doctrine (confirm = solid red; trigger = a button that opens the
confirm).

**R1 CORRECTION (reviewer, 2026-12-27 — load-bearing; verified Button.tsx:125 +
ConfirmPopup.tsx:113-115)**: the original recommendation (a) `variant="secondary"
danger` does NOT produce a button shape. Button.tsx:125 —
`const variantClass = danger && (variant === 'ghost' || variant === 'secondary')
? DANGER_GHOST : VARIANTS[variant];` — when `danger` is true, BOTH ghost AND
secondary short-circuit to `DANGER_GHOST` (Button.tsx:86 —
`text-danger-text hover:bg-danger-soft disabled:opacity-50`, NO border). So
`secondary danger` renders IDENTICALLY to the current `ghost danger` (ConfirmPopup
renders `<Button variant="ghost" danger>` — a red text link): a visual NO-OP that
does NOT fix the owner's "doesn't look like a button." (The Props comment at :101
confirms: "The destructive TRIGGER tint (ghost/secondary): red text + soft hover.")

**The fix must ACTUALLY add button shape** (reviewer's CONSTRAINT: button shape +
red signal + legible in BOTH themes; the exact classes are the builder's design
decision; ONE ConfirmPopup primitive change covers BOTH text triggers):
- (PREFERRED) ConfirmPopup-LOCAL explicit border/fill on the trigger Button —
  e.g. `variant="ghost" danger` + a `className` border (`border
  border-danger-text/40`) or a danger-soft fill + border. ConfirmPopup-LOCAL, no
  Button-machinery change. Conditional on the labelled/text mode so the icon-mode
  trigger (board red-X) stays compact per the scope ruling.
- OR modify DANGER_GHOST to carry a border (GLOBAL — must verify no unintended
  ghost/secondary-danger surface regresses, incl. the icon-mode red-X).
The REQUIREMENT (the delta) is CORRECT as written ("a button-shaped danger
treatment for labelled triggers") — only the MECHANISM note needed fixing.

**Scope — the ICON trigger (board red-X)**: DeleteControl.tsx:45 uses
`triggerIcon` (icon mode) — a DIFFERENT rendering path (a compact icon button on
a ticket card). The owner's feedback is about the SETTINGS text triggers. The
design-system requirement says "all destructive buttons look the same." DECIDE
(reviewer): scope the button-shaped treatment to the TEXT triggers (the icon
trigger stays a compact ghost icon — it is a different mode/context, on a card,
and the owner did not flag it), OR align the icon trigger too. RECOMMENDATION:
scope to the text triggers (the owner's surface); the icon trigger is a distinct
mode (a compact icon, not a labelled button) — note the alignment question for
the reviewer. ONE ConfirmPopup primitive change covers BOTH text triggers
(Restore default + Clear override share `triggerLabel` mode).

**Spec delta — MODIFIED on the design-system "Destructive actions" requirement**
(the trigger clause). See D5 for the stacking mechanics.

**Button.tsx comment hygiene**: the variant comment (Button.tsx:14-16 "ghost —
... with `danger` it is the destructive TRIGGER treatment (red text/ghost ...)")
updates to reflect the button-shaped trigger treatment (builder, code-comment
class — covered by the rename/comment surface).

## D3 — Filter-match highlight: stronger + bordered

**THE FIX**: the matched content rows (registry :235 + Prompts :768 — ONE shared
treatment) get:
- a highlight-coloured **BORDER** (the owner's explicit suggestion — "the border
  turns a highlight colour"), light + dark;
- a **stronger fill** so the match reads as prominently as the nav highlight —
  the dark variant must ACTUALLY READ (the current `amber-950/30` is too subtle).

**Mechanism (reviewer/builder pick the exact values)** — CONSTRAINT: unmistakable
("signal result better") + coherent with the design system's amber/warning token
palette. Candidates:
- Border: `border-amber-400`/`amber-500` (the `--kb-warning` token colour,
  amber-400) light + dark — e.g. `border-amber-400 dark:border-amber-500/70`.
- Fill: a STRONGER amber fill — light `bg-amber-50` (warning-soft) is OK but
  could go `amber-100`; dark needs a REAL dark-amber (e.g.
  `dark:bg-amber-950/60` or `dark:bg-amber-900/40` — more opaque than /30) so it
  reads on the dark surface.
- The border + fill together make the match read as prominently as the nav's
  white highlight. The exact colour/weight/opacity is a design decision
  (design.md constraint, builder implements + verifies both themes).

**Nav-vs-content parity (the design intent the owner named)**: the content match
should read AS PROMINENTLY as the nav highlight. Capture as the design intent;
the reviewer/builder adjudicate the exact mechanism (the nav highlight is a
white/bright background; the content match gets a bordered + filled amber).

**No requirement delta required by default** — the filter requirement
(main settings :333/:338) pins "the match [is] highlighted" (EXISTENCE); the
treatment is implementation-only → a design.md/tasks-level change. (OPTION for
the reviewer: MODIFY the filter scenario to pin "clearly/prominently highlighted"
for durability — validates cleanly since the filter requirement is in main; the
owner's "more prominent"/"signal result better" is explicit, so there is a case
for pinning it. Reviewer adjudicates.)

**e2e**: the `data-match="true"` attribute (settings.spec.ts:264) STAYS (the
attribute is unchanged — only the className). No amber-class pin exists → no pin
breaks. (If the reviewer pins prominence in the requirement, an e2e pin asserting
the border/fill could be added — "if cheap".)

## D4 — GLOSSARY supersession (add-only)

The "Destructive treatment" entry (:264) pins "red text/ghost tint (`danger`
prop) for the destructive TRIGGER." The trigger treatment changes to
button-shaped → a SUPERSESSION NOTE (appended, add-only — the established
pattern) records the button-shaped trigger treatment (the red destructive signal
+ the solid-red confirm are UNCHANGED; only the trigger's button-legibility
evolves). The "ConfirmPopup" entry (:263) does NOT pin the trigger treatment
(it pins the confirm dialog) — no supersession needed there. NO GLOSSARY entry
pins the action-bar "bottom" placement (the "Prompts section" entry :256 says
"save through the sticky bar" — placement-agnostic) — no supersession for the
move.

## D5 — Spec delta structure: MODIFIED on design-system (stacking) — VERIFIED

**RECOMMENDATION: MODIFIED on the design-system "Destructive actions — one
treatment, universal confirmation" requirement** (the trigger clause "red
text/ghost for triggers" → a button-shaped danger treatment). Single source of
truth for the trigger treatment (no duplication).

**STACKING MECHANICS (EMPIRICALLY VERIFIED 2026-12-27)**: the design-system
capability is NOT in main (created by the establish-design-system delta,
unpromoted). A throwaway test change with a MODIFIED against that requirement:
- PASSES `openspec validate <change> --type change --strict` ("is valid", exit 0)
  — the green bar (`--all --strict`) holds;
- emits an INFO: "Archive would refuse this delta: design-system: target spec
  does not exist; only ADDED requirements are allowed for new specs. MODIFIED and
  RENAMED operations require an existing spec." — the SAME class as the repo's
  two existing INFO lines (expected stacking noise, NOT an error);
- archive (promotion) refuses it UNTIL design-system's spec exists in main —
  i.e. it promotes AFTER design-system (natural sequencing: design-system FIFTH,
  this SEVENTH — owner-gated).

So the MODIFIED path is VIABLE (validate-green + archive-sequencing resolves via
the promotion order). **ALTERNATIVE (reviewer adjudicates)**: a NEW requirement
(a clean base, ADDED-only) — but that specifies the ConfirmPopup trigger in TWO
places (the design-system "red text/ghost" clause + the new requirement) — a
contradiction risk the reviewer must avoid (the new requirement would need an
explicit supersession of the design-system clause, which is fragile across two
unpromoted deltas). RECOMMENDATION: MODIFIED (single source of truth), stacking
on design-system.

## D6 — HCI grounding (consistent with the design system's heuristic set)

- **Item 1 (action-bar discoverability)**: **H1 visibility of system status**
  (the Save control must be VISIBLE/discoverable — "too easy to miss where it
  is") + **H6 recognition rather than recall** (the control sits where the user's
  eye goes on load — the top, under the header).
- **Items 2/2b (trigger legibility)**: **H6 recognition/affordance** (a control
  that does NOT look like a button is not RECOGNIZED as interactive — the owner's
  "doesn't look like a button") + **H4 consistency & standards** (one
  button-shaped destructive-trigger treatment across the surface) + **H5 error
  prevention** (a clear button affordance reduces mis-clicks on destructive acts).
- **Item 4 (filter highlight)**: **H1 visibility of system status** (the filter
  RESULT must be clearly visible — "a faint tint doesn't signal 'this is your
  match'") + **H6 recognition** (the match reads as prominently as the nav
  highlight).
- **Item 5 (Switch restyle)**: **H4 consistency & standards** (a control that
  looks like a foreign platform's widget — the iOS pill — breaks the app's
  visual system; the owner's "matches the app") + **H6 recognition** (the
  bordered/rounded treatment reads as part of kanbyte's control language; the
  on=primary/off=zinc state signal is preserved) + **H1** (the state stays
  legible in BOTH themes — the owner named light & dark).

## D7 — Switch restyle: off the iOS pill (visual consistency)

**THE FIX**: the Switch (ui/Switch.tsx — rendered in ONE place, the generic
boolean registry row Settings.tsx:262, so ALL boolean rows — live_spawn, High
thinking, … — pick it up) gets its OWN visual treatment matching the app's
control language — NOT the borderless `rounded-full` pill + sliding white knob
("old ios buttons"). CONSTRAINTS (the owner's directive + the coordinator's
addendum):
- (a) NOT the iOS pill;
- (b) matches the app's bordered/rounded control language (the FIELD_BASE
  vocabulary: `rounded border border-zinc-300 dark:border-zinc-700` — the
  TextInput/SelectInput/outline-Button treatment);
- (c) works in light AND dark (the owner named both);
- (d) PRESERVES the FULL a11y contract (`role="switch"`, `aria-checked` carries
  the state, keyboard-operable — a real button, Space/Enter, accessible label —
  the state rides aria-checked not the name, focus-visible ring,
  not-a-true/false-select) + the draft behaviour (D8 — presentational, caller
  owns state) + the setting/endpoint unchanged (same key, same PUT) + the
  live_spawn gate's no-auto-toggle contract (behaviour, untouched).

**Candidate treatments (reviewer/builder pick the exact one)**:
- (a) **BORDERED ROUNDED-RECT TRACK** (RECOMMENDATION): a `rounded` (NOT
  `rounded-full`) track with a visible border echoing FIELD_BASE
  (`border border-zinc-300 dark:border-zinc-700`), on = `bg-primary` fill (the
  established "go/on" signal — H6), off = zinc neutral; the knob becomes a
  rounded-rect (or stays round but sits in a bordered rect track). The BORDER
  is what makes it read as part of the app's control system.
- (b) LABELLED TRACK: the track carries a tiny ON/OFF text or icon inside (the
  knob slides over it) — more explicit state signalling.
- (c) KNOB-ONLY: drop the track fill; the knob itself is the control (a
  bordered square that fills on toggle) — the most "own style" option.
**RECOMMENDATION: (a)** — the bordered rounded-rect track + the on=primary/
off=zinc token semantics keep the established state signal (H6) while bringing
the control into the app's bordered vocabulary. The exact radius/knob
shape/sizes are the builder's implementation detail (verify BOTH themes). The
reviewer can prefer (b)/(c) — the owner's "their own style that matches the
app" is the bar.

**Token semantics**: on = `bg-primary` (blue — the established "go/on" signal,
per the Switch comments + H6) and off = zinc neutral are PRESERVED as the
RECOMMENDED baseline (the owner's complaint is the SHAPE — the iOS pill — not
the colour semantics). A coherent variant (e.g. an on-state border tint) is
acceptable if the reviewer approves. Light + dark systematic.

**Spec delta — NONE by default (design-level)**. The "On/off controls render as
switches" requirement (:66-72) pins the A11Y CONTRACT, NOT the visual shape —
the restyle is a design.md/tasks-level change UNDER the existing requirement.
It also CONFORMS the Switch to the "One component system" requirement's
"consistent radius, spacing, type, and focus-visible treatment" (the
`rounded-full` pill arguably DEVIATES — the restyle brings it in line; that
requirement's scenario "The components carry both themes" already demands
explicit both-theme values). (OPTION for the reviewer: MODIFY the Switch
requirement to pin the app-consistent bordered treatment for durability — it
would stack on design-system like the trigger MODIFIED (D5 mechanics); NOT
recommended by default — the a11y contract is the durable part, and the shape
is an implementation choice. Reviewer adjudicates.)

**e2e**: the role + aria-checked pins (settings.spec.ts:220-222, :492) SURVIVE
(the a11y contract is unchanged — NO pill/track-class pins exist, so nothing to
update). The theme-toggle pin (:186 "Switch to dark theme") is the D4b icon
button — a DIFFERENT control, untouched. The live_spawn gate's switch renders
through the SAME primitive (ONE render site) — it gets the new treatment
automatically; the gate's no-auto-toggle contract is behaviour, untouched.

## Reviewer adjudications (SPEC-REVIEWER, 2026-12-27 — GREEN LIGHT with R1 +
## CONFIRMATION of the five-item package; SPEC LANE CLOSED)

The reviewer green-lit the package subject to ONE correction (R1 — applied in D2
above), adjudicated the D1-D5 forks, and CONFIRMED the five-item package (the
Switch restyle / D7 — folded in per the coordinator's addendum #2 after the
initial review — ruled design-level only, below). The reviewer independently
verified R1 + the D7 grounding against disk. SPEC LANE CLOSED — the coordinator
may gate + commit + brief the builder.

- **D1 (action bar): sticky-TOP CONFIRMED** — preserves "always visible regardless
  of scroll" (the refine-ux contract is placement-agnostic; "bottom" is NOT
  requirement-pinned — verified). Placement = CONTENT-AREA (right of the section
  nav) — confirms the recommendation; full-width is an owner-testable alternative.
  NO delta (placement not pinned). e2e settings.spec.ts:1284 (in-viewport at both
  scroll extremes) + design-system.spec.ts:229 (testid backgroundColor) survive
  the move; border-t→border-b (task 1.2) cosmetic; the :1277 "sticky bottom"
  comment updates.
- **D2 (triggers): mechanism CORRECTED (R1)** — `variant="secondary" danger` does
  NOT give a button shape (Button.tsx:125 collapses ghost AND secondary into the
  borderless DANGER_GHOST when `danger` is true — a visual no-op, identical to the
  current `ghost danger` text link). The fix must add an ACTUAL border/fill
  (preferred: ConfirmPopup-LOCAL className on the trigger Button, conditional on
  labelled mode; OR a global DANGER_GHOST border — verify no unintended surface
  regresses). Exact classes = the builder's; CONSTRAINT = button shape + red
  signal + legible in BOTH themes. Scoping CONFIRMED: button shape applies to
  LABELLED/text triggers (Restore default + Clear override, ONE ConfirmPopup
  primitive change); the board red-X (DeleteControl.tsx:45, `triggerIcon` mode)
  stays a compact icon (the delta's "labelled triggers" scoping handles it; it
  keeps the red signal).
- **D3 (filter highlight): design-level only CONFIRMED** — bordered + stronger
  amber fill (light + dark; replace the too-subtle `amber-950/30` dark variant;
  token-coherent with the amber/warning palette). NO prominence-pin MODIFIED (the
  filter requirement, main settings :333/:338, pins EXISTENCE "with the match
  highlighted" only; prominence is treatment). The `data-match` attribute + e2e
  :264 pin (asserts the ATTRIBUTE; NO amber-class pin exists) survive. Nav-vs-content
  parity is the design intent. Optional "if cheap" e2e visibility pin.
- **D4 (GLOSSARY): CONFIRMED** — supersession note on "Destructive treatment"
  (:264, add-only) recording the button-shaped trigger (the red signal + the
  solid-red confirm unchanged). No supersession for ConfirmPopup (:263, pins the
  confirm dialog) or action-bar placement (no entry pins "bottom").
- **D5 (spec delta structure): MODIFIED CONFIRMED** — single source of truth (the
  NEW-requirement alternative would double-specify the trigger → contradiction
  risk). Stacking VERIFIED: the MODIFIED targets the design-system delta's
  requirement (header matches exactly); validate green + the expected
  archive-sequencing INFO; archive resolves via promotion order (design-system
  FIFTH → THIS SEVENTH). The HANDOFF "ADDED-only stacking" note is STALE (predates
  the 7649642 promotion pass); existing changes already practice
  MODIFIED-against-unpromoted.
- **D7 (Switch restyle): design-level only CONFIRMED — NO delta** (reviewer
  confirmation, 2026-12-27; grounding independently verified). The Switch
  requirement pins the a11y/behaviour contract (the durable part); the visual
  SHAPE is an implementation choice fulfilling the owner's directive — consistent
  with D1 (placement) + D3 (filter prominence). The restyle CONFORMS the Switch
  to "One component system" (the bordered/rounded control language) — a
  conformance fix, not a requirement change; pinning "app-consistent treatment"
  would be over-specification (vague; the a11y contract is what is testable). The
  OPTIONAL MODIFIED is NOT taken (tasks 5.3's "ruled OUT" record is correct).
  BUILDER: implement the BORDERED ROUNDED-RECT track (recommendation (a)) — a
  `rounded` (NOT `rounded-full`) track + a visible border echoing FIELD_BASE
  (`border border-zinc-300 dark:border-zinc-700`), on = `bg-primary` / off = zinc
  PRESERVED (the owner's complaint is the SHAPE — the iOS pill — not the colour
  semantics; H6 state signal kept); exact radius/knob shape/sizes = the builder's;
  verify BOTH themes. PRESERVE the full a11y contract + D8 draft behaviour + the
  setting/endpoint (same key, same PUT) + the gate no-auto-toggle. e2e role/aria
  pins survive; an optional "if cheap" appearance pin is fine.
- **desc length: NO trim** — there is NO requirement-desc cap (the "500" is a
  commented proposal-WORD guideline, config.yaml:18); the original already exceeds
  500; validate is green; the +53 button-shape clause is substantive. Keep it.
- **E-gate: OUT** (FRONTEND-ONLY — no src/ endpoint/wire/scope/event change;
  parity untouched). Gates: npm types:check/check/build + Playwright spawn-off;
  cargo NOT required (no .rs). D9 disabled-Save + theme icon toggle LANDED →
  no-regress (tasks 1.3/6.3). Strays 0/0 before/after. Scheduler OFF; live_spawn
  gate OFF.
- **Promotion: SEVENTH** (owner-gated; stacks on design-system). Never promote
  unprompted.

## Open items — NONE

All forks adjudicated + the five-item package CONFIRMED (spec lane closed). The
builder implements per the adjudications above — D2's R1-corrected border/fill
constraint + D7's bordered rounded-rect track — the exact classes/shapes are the
builder's within the stated constraints (button shape + red signal + both themes;
a11y contract + D8 draft behaviour + endpoint + gate behaviour preserved).