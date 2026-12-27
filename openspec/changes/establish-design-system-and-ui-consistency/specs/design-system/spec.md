# Spec Delta

## ADDED Requirements

### Requirement: Design tokens and semantic colour system

The design system SHALL define semantic colour tokens — primary (save/CTA),
danger/destructive, success/go, warning, info — in the Tailwind `@theme` block,
each with explicit light AND dark values, over a preserved zinc neutral base.
Every UI element SHALL consume the tokens (no ad-hoc or one-off colours). Light
and dark themes SHALL be catered for systematically — every element, both
themes. The error page's hardcoded hex (light-only today) SHALL be brought into
the token system.

#### Scenario: The semantic tokens exist in both themes

- **WHEN** the design tokens are defined
- **THEN** each semantic role (primary, danger, success, warning, info) carries an explicit light and a dark value over the zinc neutral base, and a token-coloured element renders correctly in both themes

#### Scenario: Every element consumes tokens

- **WHEN** any UI element is styled
- **THEN** its colour comes from a semantic token (no ad-hoc/one-off hex), and no element is light-only (the error page included)

### Requirement: One component system

KanByte's UI SHALL be built from ONE shared component system — Button
(primary/secondary/destructive/ghost variants, sizes, pending/disabled states),
Switch, TextInput/TextArea, SelectInput, ConfirmPopup, Badge, Card, and a
standardized Toast — with consistent radius, spacing, type, and focus-visible
treatment. Every page and component SHALL adopt them; ad-hoc className strings
SHALL be eliminated. Behavioural wrappers (ActionButton, dialogs) keep their
behaviour while adopting the primitives.

#### Scenario: A button renders through the system

- **WHEN** any button renders (page or component)
- **THEN** it uses the Button primitive's variant styling (not an ad-hoc class), and the ad-hoc button/input/select/badge/card classes are eliminated across pages and components

#### Scenario: The components carry both themes

- **WHEN** a shared component renders in light or dark mode
- **THEN** it has explicit values for both themes and a consistent focus-visible treatment

### Requirement: Destructive actions — one treatment, universal confirmation

Every destructive control SHALL share ONE destructive treatment (one red scale —
solid fill for the confirm act, red text/ghost for triggers); all destructive
buttons look the same. Every destructive button SHALL open a warning dialog
(what will be destroyed, no in-app undo, Cancel) before acting; dismissing makes
NO call and emits NO event. The three historical confirmation forms (board
red-X, Settings DestructiveConfirm, AgentRemove inline) SHALL unify into the ONE
ConfirmPopup pattern.

#### Scenario: Destructive buttons look the same

- **WHEN** any destructive control renders (red-X, Clear override, Restore
  default, Agent Remove)
- **THEN** it uses the one destructive treatment (the shared red scale), not one of the three historical variants

#### Scenario: Every destructive action confirms first

- **WHEN** the user activates any destructive button
- **THEN** a warning dialog states what will be destroyed + that kanbyte offers no in-app undo + offers Cancel; confirming fires the endpoint, and dismissing makes no call and emits no event

### Requirement: On/off controls render as switches

Boolean on/off settings SHALL render as Switch controls (`role="switch"`,
`aria-checked`, keyboard-operable, accessible label, both themes) — not
true/false selects. The setting itself SHALL be unchanged (same key, same save
endpoint). The `live_spawn` gate's switch SHALL render the state and SHALL NOT
imply flipping it or auto-toggle. The theme toggle is a mode choice, not an
on/off setting — it keeps the iconic sun/moon `aria-pressed` button (owner D4b
ruling, 2026-12-27).

#### Scenario: A boolean setting renders as a switch

- **WHEN** a boolean setting's row renders
- **THEN** it shows a Switch (`role="switch"`, `aria-checked` = the value), not a true/false select, and saving it fires the same `PUT /api/settings/{key}` as before

#### Scenario: The switch is operable and the gate does not auto-toggle

- **WHEN** the user focuses a boolean switch (e.g. `live_spawn`) and activates it via keyboard
- **THEN** it toggles `aria-checked` and the draft updates; the `live_spawn` gate's switch renders the state without implying a flip or auto-toggling the gate

### Requirement: Primary action colour

Save and primary CTA buttons (Save, Create Brief, Add agent, Flush config
cache) SHALL render in the primary colour — deliberate, distinct from
destructive and neutral — consistently across every section. Cancel buttons
SHALL stay neutral/ghost.

#### Scenario: The Save button carries the primary colour

- **WHEN** the sticky save bar (or any primary CTA) renders
- **THEN** its Save/CTA button uses the primary colour (distinct from the destructive red and the neutral base), consistently across sections

### Requirement: HCI-grounded visual style

The visual style SHALL be grounded in established HCI heuristics (Nielsen's ten
usability heuristics); the design SHALL record which heuristic drives which
decision (the mapping table in design.md). "Beautiful" (the owner's ask) SHALL
be realised as aesthetic and minimalist coherence (H8) with no ad-hoc clutter.
The HCI reasoning SHALL be on record, not just the outcome.

#### Scenario: The style maps to heuristics

- **WHEN** a visual-style decision is made (one button system, semantic colour, destructive dialogs, switches, primary colour, both themes)
- **THEN** it cites the heuristic(s) it serves (H4 consistency, H5 error prevention, H1 status visibility, H6 recognition, H8 minimalism, …) and the mapping is recorded in design.md