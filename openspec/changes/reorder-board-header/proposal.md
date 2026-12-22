# Proposal

## Why

The owner wants the board's top menu bar reordered to a fixed layout: **KanByte, Live, + New Brief, All (and other tabs as they appear)** on the left, then **right-aligned: the theme toggle and the settings icon, with the settings icon at the furthest-right position**.

Today's header (Board.tsx:89-140) renders: `KanByte | theme toggle | gear | TagFilter (All + tag pills) | [right cluster:] Live + New Brief`. The Live indicator and New Brief sit in the right cluster; the theme toggle and gear sit next to the brand. The reorder moves Live + New Brief into the left group (after the brand) and theme + gear into the right cluster (theme first, gear furthest right).

## What Changes

- **Header order pinned (ADDED board-ui requirement)**: left→right — KanByte brand title, Live connection indicator, New Brief creation affordance, tag filter (the All control plus the tag tabs as they appear); right-aligned — theme toggle, then the settings affordance at the furthest-right position. No spec requirement ever pinned the order (it was emergent from the implementation), so this is a new requirement, not a supersession.
- **Pure repositioning — nothing else changes**: every control keeps its behavior, endpoint wiring, labels, `aria-*` attributes, and `data-testid`s (e2e selectors are role/testid-based and position-independent, so no existing test breaks); the header keeps its `flex-wrap` behavior (narrow viewports wrap, order preserved).
- **No API surface delta**: no endpoints, scopes, events, or parity-matrix changes; the E-gate coverage test is untouched. Click-through checklist gets a header-order note; no AGENT_API or GLOSSARY change (layout, not terminology).

Out of scope: any control behavior/label change; the tag filter's rendering (All + tag pills stay as-is — "tabs" is the owner's word for the tag pills); responsive redesign beyond preserving wrap.

## Impact

- Affected specs: `board-ui` (one ADDED requirement). Stacked on `add-kanbyte-foundation`, `add-settings-page` (its header-affordance requirement is uncontradicted — the gear still exists, just right-aligned).
- Affected code: `resources/js/pages/Board.tsx` (header JSX order), one e2e order assertion. Builder-sequencing note: `add-agent-registry` (queued) also touches Board.tsx (card-level, not header) — rebase, no conflict expected. Additive commits only.