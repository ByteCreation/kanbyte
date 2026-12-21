# Spec Delta

## Purpose

Adds the board-side surface for settings: a header affordance into the settings page, and migrates the theme toggle's persistence from client-only localStorage to the server-side settings store (parity + audit), keeping the FOUC-safe pre-paint application.

## ADDED Requirements

### Requirement: Settings affordance

The board header SHALL provide a Settings affordance (icon button) that navigates to the settings page. It SHALL be keyboard-operable and expose its purpose to assistive technology.

#### Scenario: Opening settings from the board

- **WHEN** the user activates the Settings affordance
- **THEN** the settings page loads showing all configurable items with their effective values and sources

### Requirement: Theme persists through the settings store

The theme toggle SHALL persist the explicit choice through the server-side settings store (key `theme`; unset = follow the OS `prefers-color-scheme`), and the FOUC-safe head script SHALL apply the server-rendered theme before first paint. The toggle SHALL write optimistically and revert with a surfaced error if the write fails. The previously used client-side storage SHALL no longer be read or written.

#### Scenario: Toggle persists across browsers and reloads

- **WHEN** the user toggles to dark and reloads in any browser
- **THEN** the server-rendered head script applies dark before first paint, and the choice is visible via `GET /api/settings`

#### Scenario: Theme unset follows the OS

- **WHEN** no theme override exists and the OS prefers light
- **THEN** the board renders light before first paint

#### Scenario: Failed write reverts

- **WHEN** the settings write for the theme fails
- **THEN** the toggle reverts to the last known theme and the error is surfaced