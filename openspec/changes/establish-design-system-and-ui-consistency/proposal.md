# Proposal — establish-design-system-and-ui-consistency

## Why

The owner issued a **full UI/UX design-system overhaul** directive (2026-12-27),
verbatim:

> "buttons and other UI elements need to be clearer and have a consitant
> [consistent] style. go though [through] all UI elemnts [elements] presnet
> [present] on KanByte and the common elements not yet used and produce this
> style. good design with a focus on UX is the way to go. each element needs to
> be clear from a HCI pov and consistant [consistent]. the light & dark themes
> need to be catered for. If the button is destrutive [destructive] and
> appriate [appropriate] colouyr [color] for this is required. constanntcy
> [consistency] is needed such as all descriuve [destructive] buttons look the
> same and have warning diaglogs [dialogs] when clicked to confirm destructive
> action. save should be an appropiate [appropriate] colour. use HCI herustics
> [heuristics] to define the visual style. on / off buttons ought to be
> switches. make the interface beautiful"

This is a **design-system-level change** (bigger than the last two batches):
KanByte's UI has grown organically — every page and component carries AD-HOC
className strings, destructive actions have THREE inconsistent red treatments
AND three different confirmation forms, boolean settings render as true/false
SELECTs, the save button is monochrome, and the error page has no dark theme
at all. The owner wants ONE consistent, HCI-grounded visual style across every
element, in both themes.

Decomposed into requirements:

- **R1** — audit ALL UI elements present + identify common/standard elements NOT
  yet used; produce ONE consistent visual style for all of them.
- **R2** — every element clear from an HCI standpoint + consistent; ground the
  visual style in HCI HEURISTICS (the owner explicitly: "use HCI heuristics to
  define the visual style" — the reasoning goes ON RECORD).
- **R3** — light AND dark themes catered for SYSTEMATICALLY (every element, both
  themes).
- **R4** — destructive buttons: an appropriate (danger) colour, CONSISTENT ("all
  destructive buttons look the same") AND a warning dialog on click confirming
  the destructive action (extend the binding destructive-confirm doctrine's
  coverage + visual consistency).
- **R5** — save: an appropriate colour (currently monochrome `bg-zinc-900` — the
  owner wants a deliberate primary/positive colour).
- **R6** — on/off controls → SWITCHES (boolean settings render as a true/false
  SELECT; the theme toggle is an `aria-pressed` button).
- **R7** — "make the interface beautiful" — overall UX/aesthetic polish.

## What Changes

ONE change covering the whole directive (the design system IS its application —
a foundation change with no applied pixels delivers nothing the owner can see;
recorded reasoning in design.md D7):

- **Design tokens + semantic colour system (R2/R3).** Semantic colour tokens in
  the Tailwind v4 `@theme` block (`resources/css/app.css`): **primary** (save/
  CTA), **danger/destructive**, **success/go**, **warning**, **info**, over the
  preserved **zinc neutral base** — each with explicit LIGHT + DARK values.
  Every element consumes tokens; ad-hoc/one-off colours eliminated. The error
  page's hardcoded hex (no dark theme today) is brought into the system.
- **One component system (R1/D1).** A small shared `ui/` component set —
  **Button** (variants: primary / secondary / destructive / ghost / icon; sizes;
  pending/disabled states), **Switch** (on/off), **TextInput / TextArea /
  SelectInput** (consistent border/focus/disabled states), **ConfirmPopup** (the
  unified destructive-confirmation pattern), **Badge**, **Card** — plus
  standardized **Toast**. Every page + component adopts them; ad-hoc className
  strings eliminated. "Common elements not yet used" that enter the system:
  Switch, a Button primitive, loading/pending states, focus-visible rings,
  input error/validation states.
- **Destructive consistency + universal confirmation (R4/D3).** ONE destructive
  treatment (colour + shape) across ALL destructive controls; EVERY destructive
  button gets a warning dialog before acting. The THREE current confirmation
  forms (board red-X popup, Settings DestructiveConfirm popup, AgentRemove
  inline two-step) unify into the ONE ConfirmPopup pattern.
- **On/off → switches (R6/D4).** Boolean settings render as a Switch
  (`role="switch"`, `aria-checked`, keyboard-operable, both themes) instead of a
  true/false select. The `live_spawn` gate's switch RENDERS the state — it never
  implies flipping it (the gate stays false; the owner flips it deliberately).
  **Fork (D4b):** whether the theme toggle also becomes a switch (recommended —
  consistency; the owner's "on/off → switch" + the coordinator's D4) vs keeping
  the iconic sun/moon button — reviewer adjudicates.
- **Primary/save colour (R5/D5).** Save + CTA buttons (Save, Create Brief, Add
  agent, Flush config cache) render in the PRIMARY colour — deliberate, distinct
  from destructive + neutral; consistent across every section.
- **HCI grounding (R2/R7).** The visual style is grounded in Nielsen's 10
  usability heuristics; the mapping (which heuristic drives which decision) is
  recorded in design.md + cited by the spec — the owner wants the HCI reasoning
  on record, not just the outcome.

## Impact

- **Capabilities**: a NEW `design-system` capability (ADDED-only — no stacking)
  + `settings` (MODIFIED — control vocabulary + row layout) + `board-ui`
  (MODIFIED — theme-toggle a11y, IF the D4b fork converts it).
  - `design-system` (NEW): ~6 ADDED requirements — semantic colour tokens +
    both themes; one component system; destructive consistency + universal
    confirmation; on/off switches; primary/save colour; HCI grounding.
  - `settings`: MODIFIED "Settings row layout — name left, control right,
    description beneath" (the requirement pins "booleans stay selects" — now
    switches); MODIFIED "Draft-then-save editing" (control vocabulary gains
    switch); MODIFIED "Theme quick access mirrors the board toggle" (IF D4b
    converts the theme toggle). Stacks on MAIN (clean — these are promoted
    requirements, distinct from the in-flight stage-models delta's requirements).
  - `board-ui`: MODIFIED "Light/dark theme toggle" (the assistive-technology
    scenario — pressed → switch-checked, IF D4b converts). Stacks on MAIN.
- **E-GATE — OUT OF SCOPE (verified).** This is presentation-only (D8): NO
  endpoint, wire-shape, scope, or event changes. The switches set the SAME
  settings via the SAME save mechanism (draft → Save → `PUT
  /api/settings/{key}`); the theme toggle uses the SAME `PUT
  /api/settings/theme`. No new routes → `docs/parity-matrix.md` +
  `docs/AGENT_API.md` untouched; `tests/parity_matrix_coverage.rs` stays green
  (route tally unchanged). Verified, not assumed.
- **Unpromoted-capability stacking.** The NEW `design-system` capability is
  ADDED-only (the new-capability rule). The `settings` + `board-ui` MODIFIEDs
  target PROMOTED (main) requirements — clean, and DISTINCT from the in-flight
  `refine-settings-prompts-and-stage-models` delta's settings requirements
  (no overlap — it touches "Stage prompts settings section" / "Destructive
  actions require confirmation" / adds "Settings header Live indicator"; this
  change touches "Settings row layout" / "Draft-then-save editing" / "Theme
  quick access"). Both are unpromoted settings deltas; openspec stacks them.
- **Promotion order** (for the coordinator): redesign-single-ticket-lifecycle →
  add-stage-prompt-files → refine-settings-ux-and-prompt-variables →
  refine-settings-prompts-and-stage-models → THIS change. Never promote
  unprompted (owner-gated).
- **GLOSSARY**: ADD-only — a "Design system" entry (+ component-term entries:
  Switch, ConfirmPopup, destructive treatment) per the add-only discipline;
  existing "Red X / delete" + "Red X delete with confirmation" entries stay
  accurate (their behaviour is unchanged — only the visual unifies).
- **No migrations** (presentation-only — verified; forward-only convention
  unaffected).
- **Scope boundary (D8)**: presentation-focused. NO behaviour changes — the
  switch for `live_spawn` renders/sets the existing setting (same endpoint, same
  semantics); the destructive dialogs are the EXISTING doctrine (this extends
  visual consistency + coverage, not new behaviour). Any behavioural change is
  scope creep (flagged, not absorbed).
- **Standing rules held**: planning-only (openspec artifacts + validation; no
  app code/tests/docs outside `openspec/`); NOT committed; no live agents; dev
  :8000 + live_spawn gate untouched; scheduler OFF.