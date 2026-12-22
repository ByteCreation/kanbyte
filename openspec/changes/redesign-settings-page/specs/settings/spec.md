# Spec Delta

## Purpose

Respecs the configuration page against the owner's reference UI: a master-detail settings shell (vertical section nav + per-section panes) with draft-then-save editing, over the unchanged settings parity surface.

## ADDED Requirements

### Requirement: Settings shell with section navigation

The settings page SHALL render as a master-detail shell: a vertical section navigation — one item per registry group, in registry order — plus one content pane for the active section. Selecting a nav item SHALL show its pane; the active item SHALL be visually distinct and marked for assistive technology. New registry groups SHALL appear in the nav without shell changes.

#### Scenario: Navigating sections

- **WHEN** the user selects a different section in the nav
- **THEN** its pane renders with the section's items, and the nav marks the active section

#### Scenario: A new group is added to the registry

- **WHEN** the registry gains a group
- **THEN** the nav shows it and its pane renders its items, with no shell change

### Requirement: Section panes with helper text

Each pane SHALL show the group label as its heading and the group's description as helper text when present, and its items with their source badge, validation, and take-effect. Secret items SHALL stay locked valueless with an "edit via environment" note.

#### Scenario: Pane rendering

- **WHEN** a section with a description and a secret item renders
- **THEN** the heading + helper line show, items carry their metadata, and the secret item shows no value

### Requirement: Draft-then-save editing

Pane fields SHALL render as editable drafts (input or select per the item's type). The pane footer SHALL offer Cancel (discards all drafts, no requests) and Save (for each draft differing from its resolved value, one `PUT /api/settings/{key}` — one `config_changed` event per changed key; successful saves stand on partial failure). Per-row Clear override SHALL remain available while a db override exists.

#### Scenario: Saving a section

- **WHEN** the user edits two items in a pane and presses Save
- **THEN** one PUT fires per changed item, each logs its `config_changed` event, and the page reloads showing the new effective values

#### Scenario: Cancel discards drafts

- **WHEN** the user edits drafts and presses Cancel
- **THEN** all drafts revert to their resolved effective values with no requests sent

#### Scenario: Partial save failure

- **WHEN** one item's PUT fails during a section save
- **THEN** the successful saves stand, the failure toasts with the API's message, and that draft stays for correction

### Requirement: Settings-local search

The settings page SHALL offer a filter input above the section nav that filters the nav and pane contents by item label, key, or effective value (case-insensitive); sections with no matching items SHALL be filtered from the nav while filtering is active.

#### Scenario: Filtering to a setting

- **WHEN** the user types "heartbeat" in the settings filter
- **THEN** only the matching item(s) and their sections remain visible, with the match highlighted

### Requirement: Existing settings invariants are preserved

The redesign SHALL NOT regress the settings capability's requirements: effective value + source (db/env/default) + validation + take-effect per item; secrets valueless; resolution order displayed via the source badge; the back-to-board affordance; thin-client rendering (server-resolved props, reload after writes, shared toast channel); and the unchanged parity surface (same endpoints, scopes, events — no new endpoint is introduced by the redesign).

#### Scenario: Parity surface unchanged

- **WHEN** the redesigned page is exercised
- **THEN** every write travels the existing `PUT`/`DELETE /api/settings/{key}` endpoints and the parity matrix's settings mapping stays valid