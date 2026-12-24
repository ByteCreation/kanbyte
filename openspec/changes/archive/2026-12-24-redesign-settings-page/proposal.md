# Proposal

## Why

The owner provided a settings-UI reference (a master-detail settings shell: vertical section nav + per-section content pane with draft fields and Cancel/Save) and asked for the kanbyte configuration page to be re-spec'd against it. Today's settings page (add-settings-page task 6.1, built at `cbfbb47`) is a single scrollable list: every registry row inline with its own Edit/Save/Clear controls, no section navigation, no section-level helper text, no draft-then-save editing model.

## The reference image, in UI-spec terms

- **App shell**: left sidebar — brand block; nav section "Menu" (Overview, Courses, Planning, Statistics); nav section "Account" (Messages with a count badge; Settings in active state: filled pill + gear icon); bottom promo card ("Invite Friend" illustration + secondary CTA).
- **Top bar**: search input ("Search or type"); right cluster: sparkle icon button, notification bell with alert badge, circular user avatar.
- **Settings page**: page title; **master-detail layout** — left column: vertical section nav (icon-dot + label per section; active item filled); right column: the active section's pane — section heading + helper text ("This information will be displayed publicly so be careful what you share."), sub-grouped labeled form fields in a 2-column grid (text inputs, one textarea), a field hint line, and a right-aligned footer action row: **Cancel** (ghost) + **Save** (primary).
- **States**: active nav fill; badge counts; editable draft fields; per-section save/cancel.

## What Changes (kanbyte mapping — proposed)

- **Settings shell**: the settings page becomes master-detail — a vertical section nav rendered from the server registry's GROUPS (data-driven; new groups additive, per add-settings-page D6) + one content pane per section. Replaces the single scrollable list.
- **Section panes with helper text**: each pane shows the group's label as heading + a description line (the settings registry gains a per-group `description` field carried on the existing response — no new endpoint).
- **Draft-then-save editing**: fields render as editable drafts (text input / select per the item's type); the pane footer carries Cancel + Save. **Save fires ONE `PUT /api/settings/{key}` per changed field** (same parity endpoints; one `config_changed` event per changed key — audit unchanged); **Cancel discards all drafts** in the pane. Per-row inline Edit/Save/Cancel is replaced; the per-row **Clear override** action stays (it is a DELETE, distinct from editing); secret rows stay locked valueless ("edit via environment").
- **Kept from the current page** (restated as ADDED so nothing regresses): effective value + source badge (db/env/default) + validation + take-effect per item; the "← Board" affordance; secrets listed valueless; the page stays thin-client (server-resolved props, reload after writes, shared toast channel).
- **Settings-local search**: a filter input above the nav that filters the nav + panes to matching items (label/key/value) — the reference's top-bar search adapted to a settings scope.
- **Agents group pane**: the shell renders it per add-agent-registry's spec (registry table + inline management) when that change lands; the shell itself is group-agnostic.

## Pushback (out of scope, with reasons)

- **Top-bar search / notification bell / avatar / Messages badge**: kanbyte has no such surfaces — single user, no login, no notifications, no messaging channel. The reference's app chrome does not map; only the settings-scoped search is adapted.
- **Sidebar menu (Overview/Courses/Planning/Statistics) + Invite Friend promo**: product chrome of the reference app; kanbyte's navigation is the board (header gear + back affordance) — no sidebar.
- **No new endpoints/scopes/events**: the redesign is a presentation change over the EXISTING settings parity surface (GET list / PUT / DELETE). The only server-side addition is the per-group `description` metadata field. Parity matrix: the settings row's endpoint mapping is unchanged; the click-through checklist's settings row is reworded in-change.

## Impact

- Affected specs: `settings` (ADDED layout/editing-model requirements; supersedes the single-list layout details of add-settings-page task 6.1's rendering, not its parity/secrets/resolution requirements), `board-ui` (settings affordance unchanged — restated only if needed).
- Affected code: `resources/js/pages/Settings.tsx` (shell + panes + drafts + save-batch), settings registry group metadata (`description`), `e2e/settings.spec.ts` selectors, docs (checklist row 29, AGENT_API unchanged — no API delta beyond the response field). Additive commits only; kanbyte contains NO LLM logic.