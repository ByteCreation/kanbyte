# Proposal — refine-settings-discoverability-and-legibility

## Why

The owner ran a post-landing UI polish pass on the settings page (2026-12-27),
verbatim, in two messages moments apart:

> "oh, I see it. missed it. needs to be at the top under the menu bar, it'ss too
> easy to miss where it is. also 'Restore default' doesn't look like a button,
> 'Clear override' doesn't look like a button"

> "filter settings works weel but [screenshot] highlighted section doesn't
> highlight fully, needs to be more prominant like perhaps the border turns a
> highl;ight colour along with the nav section? somehtign to signal result
> better"

> "the toggle buttons need a new style, they look too much like old ios buttons,
> need to have their own style that matches the app in light & dark modes"

Context: the owner FOUND the Save button after a hard reload — the D9
disabled-Save legibility fix IS working (verified headlessly in dark mode: idle
= muted slate chip, edited = bright blue; both in-viewport). So this is a
DISCOVERABILITY + LEGIBILITY + VISUAL-CONSISTENCY pass, not an invisibility fix.
Five items:

1. **Action bar placement** — the sticky Save/Cancel bar is too easy to miss at
   the BOTTOM; move it to the TOP, under the header ("menu bar").
2. **"Restore default" legibility** — the Prompts-pane per-row destructive
   trigger doesn't look like a button.
3. **"Clear override" legibility** — the registry-row destructive trigger (shown
   when `source === 'file'`) doesn't look like a button.
4. **Filter-match highlight strength** — the content-side match highlight
   "doesn't highlight fully" (the dark variant is a very subtle 30% amber); it
   needs a highlight-coloured border + a stronger fill so the result reads as
   prominently as the nav highlight ("signal result better").
5. **Switch restyle** — the boolean on/off control (ui/Switch) looks "too much
   like old ios buttons" (a borderless `rounded-full` pill track + a white
   sliding knob); it needs its OWN style matching the app's bordered/rounded
   control language, in light AND dark modes.

## What Changes

- **Action bar: bottom → top (under the header).** The ONE sticky action bar
  (`settings-action-bar`, Cancel + Save) moves from `sticky bottom-0` to the top
  (under the page header: brand + Live + "Settings" + theme toggle + close-X).
  The "sticky … always visible regardless of scroll" contract is PRESERVED
  (placement-agnostic in the requirement); the move is a design-level change
  (the requirement does NOT pin "bottom" — verified). RECOMMENDATION: sticky-top
  (keeps the bar always visible at the prominent top; the reviewer adjudicates
  sticky-top vs static-top + full-width vs content-area placement).
- **Destructive triggers read as BUTTONS.** "Restore default" + "Clear override"
  (both ConfirmPopup text triggers) get a BUTTON-SHAPED treatment — an
  outline/bordered button keeping the red destructive signal — instead of the
  current text-only `ghost danger` (red text link). The destructive SEMANTICS
  stay: the trigger still opens the confirm; the confirm stays the solid red
  fill (D3's one-red-scale holds). ONE ConfirmPopup primitive change covers BOTH
  triggers (they share `triggerLabel` mode). The board red-X (an ICON trigger,
  `triggerIcon` mode) is a different mode — confirm it is unaffected or
  intentionally aligned.
- **Filter-match highlight strengthened.** The matched content rows (registry +
  Prompts — one shared treatment) get a highlight-coloured BORDER (the owner's
  suggestion — amber, light + dark) PLUS a stronger fill so the match is
  unmistakable and reads as prominently as the nav highlight. The dark variant
  must actually read (the current `amber-950/30` is too subtle). Coherent with
  the design system's amber/warning token palette. The `data-match="true"`
  attribute + the e2e filter pin survive (the pin asserts the attribute, not the
  class).
- **Switch restyle (off the iOS pill).** The boolean on/off control (ui/Switch —
  rendered in ONE place, the Settings boolean row) gets its OWN visual treatment
  matching the app's bordered/rounded control language (the `rounded border
  border-zinc-300 dark:border-zinc-700` field vocabulary) — NOT the borderless
  `rounded-full` pill + sliding white knob. Light AND dark systematic. The FULL
  a11y contract is PRESERVED (`role="switch"`, `aria-checked`, keyboard-operable,
  accessible label, both themes, not-a-true/false-select) + the draft behaviour
  (D8 — presentational, caller owns state). The on/off token semantics stay
  coherent (on = primary blue = the established "go/on" signal, off = zinc
  neutral) OR a coherent variant the reviewer approves.
- **GLOSSARY supersession** (add-only): the "Destructive treatment" entry pins
  "red text/ghost tint for the destructive TRIGGER" — a supersession note records
  the button-shaped trigger treatment.

## Impact

- **Capabilities**: ONE spec delta — a MODIFIED on the design-system
  "Destructive actions — one treatment, universal confirmation" requirement
  (the trigger clause "red text/ghost for triggers" → a button-shaped danger
  treatment). The design-system capability is NOT yet in main (created by the
  establish-design-system delta, unpromoted), so this MODIFIED STACKS on that
  delta (promotes after design-system — natural sequencing: design-system is
  FIFTH, this is SEVENTH). VERIFIED: a MODIFIED against an unpromoted
  requirement passes `openspec validate` (the green bar) with an expected
  archive-sequencing INFO line (the same class as the repo's two existing INFO
  lines); archive refuses it until design-system's spec exists in main.
  ALTERNATIVE (reviewer adjudicates): a NEW requirement (clean base but the
  trigger treatment would be specified in two places — contradiction risk).
- **No delta for the action-bar move** — "bottom" is NOT requirement-pinned (the
  refine-ux delta's "ONE sticky action bar — always visible regardless of scroll"
  is placement-agnostic; "bottom: 0" lives only in that delta's design.md/tasks +
  an e2e comment). The move is a design.md/tasks-level change under the existing
  requirement. (OPTION, reviewer: pin prominence/placement in the requirement —
  a MODIFIED on the refine-ux delta, which also stacks.)
- **No delta required for the filter highlight** — the filter requirement (main
  settings spec) pins "the match [is] highlighted" (EXISTENCE, not
  treatment/strength); the treatment is implementation-only. (OPTION, reviewer:
  MODIFY the filter scenario to pin "clearly/prominently highlighted" for
  durability — validates cleanly since the filter requirement is in main.)
- **No delta required for the Switch restyle (by default)** — the design-system
  "On/off controls render as switches" requirement pins the A11Y CONTRACT
  (role/aria-checked/keyboard/label/both-themes/not-a-select), NOT the visual
  shape (the pill/knob/borderless-track is implementation-only). The restyle is
  a design.md/tasks-level change UNDER the existing requirement (a11y contract
  unchanged), conforming the Switch to the "One component system" requirement's
  "consistent radius" + the app's bordered control language. (OPTION, reviewer:
  MODIFY the Switch requirement to pin the app-consistent bordered treatment for
  durability — it would stack on design-system like the trigger MODIFIED.)
- **Gates**: FRONTEND-ONLY (resources/js + CSS tokens; no src/ endpoint/wire/
  scope/event change) → npm types:check/check/build + Playwright spawn-off;
  cargo NOT required (no .rs touched); E-gate OUT (parity untouched). The D9
  disabled-Save fix + the theme icon toggle are LANDED and must NOT regress.
- **Promotion order** (for the coordinator): THIS is the SEVENTH — redesign →
  add-stage-prompt-files → refine-settings-ux → stage-models → design-system →
  branding → THIS. Never promote unprompted (owner-gated). If it MODIFIES the
  design-system delta, it stacks on design-system (promotes after it).
- **Standing rules held**: planning-only (openspec artifacts + validation; no
  app code outside `openspec/`); NOT committed; no live agents; strays 0/0
  before AND after (builder lane); dev :8000 (PID 2584145) untouched until
  landing; scheduler OFF; live_spawn gate OFF.