# Design

## D1 — master-detail shell, data-driven from the registry

The settings page renders as the reference's master-detail: a vertical section nav (one item per registry GROUP, in registry order — data-driven so new groups are additive per add-settings-page D6) + one content pane for the active section. The nav is client state (which section is shown); the ITEMS come from the server-resolved props (thin client, decision 9 — identical to GET /api/settings). No new endpoint: the nav is assembled from the group field the response already carries.

## D2 — per-group description metadata

Each pane shows the group label as its heading + a helper description line (the reference's "This information will be displayed publicly…" pattern). The settings registry gains a per-group `description` string carried on the existing `GET /api/settings` response (per item, or a groups array — implementation's choice; no new endpoint, no scope change). Missing description = pane renders without the helper line (graceful).

## D3 — draft-then-save editing model

Pane fields render as EDITABLE DRAFTS from the start (input/select per the item's type — replacing the current read-then-Edit toggle): text, boolean select, choice select (theme), per the registry's validation metadata. The pane footer carries Cancel + Save (the reference's action row):

- **Save**: for each field whose draft differs from its resolved effective value, fire ONE `PUT /api/settings/{key}` (the existing parity endpoint); one `config_changed` event per changed key — the audit trail is per-key, unchanged. Partial failure: successful saves stand, the failed field's error toasts through the shared channel and its draft stays for correction (the reference's Save is per-section; kanbyte's per-key endpoints make the section save a batch of independent puts — reported field-by-field).
- **Cancel**: discard ALL drafts in the pane (reload not required — drafts are client state; resolved values are untouched).
- **Clear override** stays a per-row action (DELETE — a distinct operation from editing; shown only while source=db, as today).
- **Secret rows**: locked valueless + "edit via environment" note (D5 of add-settings-page — unchanged; the reference's "Security" section has no kanbyte counterpart beyond this locked row treatment).

## D4 — settings-local search

A filter input above the nav filters BOTH the nav (sections with matching items stay) and the pane contents (matching items highlight / non-matching dim or hide — implementation's choice, spec fixes the behavior: filtering by label, key, or effective value, case-insensitive). This is the reference's top-bar search adapted to settings scope; kanbyte has no app-level global search (pushback in the proposal).

## D5 — kept invariants (restated as ADDED)

The redesign must not regress add-settings-page's requirements: effective value + source badge + validation + take-effect per item; secrets valueless; resolution db → env → default displayed via the source badge; "← Board" affordance in the settings header; page is thin-client (server-resolved props, reload after successful writes, shared toast channel); theme stays a settings row in the Appearance section (server-backed, head script unchanged). The parity surface is UNCHANGED: same three endpoints, same scopes, same events — the parity-matrix settings row's endpoint mapping stays valid (its control-family wording is reworded in-change).

## D6 — a11y + keyboard

Nav items are real buttons (or links) with `aria-current` on the active section; focus-visible states; the search input labelled; Save/Cancel real buttons; drafts keyboard-operable (native inputs). The reference's icon-dots are decorative (aria-hidden); labels carry the meaning.

## D7 — Agents group pane

The shell renders the Agents group per add-agent-registry's spec (registry table + inline add/edit/disable) when that change has landed; the shell itself is group-agnostic (a group with no dedicated pane logic renders its settings items as drafts, like any other). Stacking note: this change does NOT implement registry CRUD — it provides the shell the registry pane lives in; build order is either way (the shell falls back to draft rendering for any group).