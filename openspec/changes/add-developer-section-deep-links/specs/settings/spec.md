# Spec Delta

## Purpose

Two upgrades to the settings shell's section nav: a **Developer** section that homes developer-facing settings (moving `live_spawn` into it), and **URL-addressable sections** (deep links via `?section=<slug>`) — both over the unchanged settings parity surface (no new endpoint, route, scope, or event).

## ADDED Requirements

### Requirement: Developer settings section

The settings registry SHALL carry a **Developer** group — the designated home for developer-facing settings — rendered as the LAST section of the settings nav (after Agents), preserving the existing sections' relative order. The `live_spawn` item SHALL render in the Developer section instead of Agent runtime. Future developer-facing keys SHALL join the group through registry group metadata alone, with no shell change.

#### Scenario: Live spawn renders under Developer

- **WHEN** the user opens the settings page
- **THEN** the nav shows the Developer section as its last item (Appearance remains the default-on-arrival section), and the `live_spawn` row renders in the Developer pane — not in the Agent runtime pane

#### Scenario: A future developer-facing key joins via metadata

- **WHEN** a key is registered with the Developer group in the registry
- **THEN** it appears in the Developer pane with no shell change (data-driven nav)

#### Scenario: The parity surface carries the move

- **WHEN** an agent reads `GET /api/settings`
- **THEN** `live_spawn`'s `group` is `Developer` and the response shape is unchanged — no new endpoint, scope, or event is introduced

#### Scenario: Helper text follows the move

- **WHEN** the Developer and Agent runtime panes render
- **THEN** the Developer pane shows its description line, and the Agent runtime helper text no longer mentions the moved spawn gate

### Requirement: URL-addressable settings sections (deep links)

The settings page's selected section SHALL be reflected in the URL as the query parameter `section`, whose value is the group's slug (lowercase group name, spaces → hyphens). Landing on `/settings?section=<slug>` with a slug matching a registry group SHALL activate that section; an unknown or missing `section` SHALL fall back to the default first section without error. Selecting a nav item SHALL update the URL client-side without a server round-trip.

#### Scenario: A deep link lands on a section

- **WHEN** the user opens `/settings?section=developer`
- **THEN** the Developer pane is active and the nav marks Developer

#### Scenario: Selecting a section reflects in the URL

- **WHEN** the user clicks a nav item
- **THEN** the URL's `section` parameter becomes that group's slug, with no page reload and no server request (a history replace — no history entry is added)

#### Scenario: An unknown section falls back

- **WHEN** the URL carries a `section` value that matches no registry group
- **THEN** the default first section (Appearance) is active and no error is surfaced

#### Scenario: The selection survives a save

- **WHEN** the user saves a change in a section and the page reloads
- **THEN** the same section is active after the reload

#### Scenario: Parity surface unchanged

- **WHEN** this change is exercised
- **THEN** every write travels the existing `PUT`/`DELETE /api/settings/{key}` endpoints, the server serves `/settings` identically with or without the `section` parameter (items remain server-resolved props — thin client), the settings-local filter stays out of the URL, and the parity matrix's settings mapping stays valid