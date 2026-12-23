# Spec Delta

## Purpose

Adds the settings-header top-right control group: the board's theme toggle (quick-access parity) and a close control that returns to the board — pure frontend, ZERO API surface delta (the toggle reuses the existing `PUT /api/settings/theme`).

## ADDED Requirements

### Requirement: Settings header top-right controls

The settings header SHALL gain a right-aligned control group at its top-right holding the theme toggle and the close control, with the close control furthest right (mirroring the board header's order). The existing left-side content — the "← Board" button, the "Settings" heading, and the helper span — SHALL remain unchanged.

#### Scenario: The header's right group renders

- **WHEN** the /settings page loads
- **THEN** the theme toggle and the close control are visible in the header's top-right group, the close control is furthest right, and the left side (← Board, heading, helper span) is unchanged

### Requirement: Close control returns to the board

The settings header's close control SHALL be a keyboard-operable button (a real `<button>`) rendering the project's existing X icon, labelled "Close settings" with a stable testid (`settings-close`), and SHALL navigate to the board — the same `router.visit('/')` behaviour as the "← Board" button, which stays in place.

#### Scenario: Activating the close control loads the board

- **WHEN** the user clicks or keyboard-activates the close control
- **THEN** the board loads (the app URL becomes `/`), exactly as the "← Board" button does, and the ← Board button itself is unchanged

### Requirement: Theme quick access mirrors the board toggle

The settings header's theme toggle SHALL mirror the board's contract: the icon shows the target theme (sun → light, moon → dark), `aria-label`/`title` are conditional on the current theme, `aria-pressed` carries the dark state, and the toggle writes optimistically through the EXISTING `PUT /api/settings/theme` with revert + surfaced error on failure (`lib/theme`). The Appearance pane's theme row stays — the header toggle is additive quick access. No endpoint/scope/event changes.

#### Scenario: The header toggle flips the theme

- **WHEN** the user activates the header theme toggle
- **THEN** a `PUT /api/settings/theme` request fires (optimistic), the applied theme flips, and the control's icon/`aria-pressed` update; on failure the theme reverts and the error is surfaced

#### Scenario: The Appearance theme row coexists

- **WHEN** the Appearance pane renders
- **THEN** its theme row is still present and saves through the pane — the header toggle neither removes nor replaces it