# Spec Delta

## Purpose

Gives the user explicit control over the board's appearance: a light theme and a toggle between light and dark, instead of following the OS `prefers-color-scheme` with no manual override.

## ADDED Requirements

### Requirement: Light/dark theme toggle

The board SHALL offer a theme toggle that switches between a light theme and a dark theme, SHALL persist the user's explicit choice across reloads, and SHALL default to the OS `prefers-color-scheme` when no choice has been made. The toggle SHALL be operable by keyboard and SHALL expose its state to assistive technology.

#### Scenario: Toggling to light

- **WHEN** the board is in dark mode and the user presses the theme toggle
- **THEN** the `.dark` class is removed from the document, the board renders its light variants, and the choice is persisted

#### Scenario: Choice persists across reloads

- **WHEN** the user has toggled to light and reloads the board
- **THEN** the board renders light without a flash of the dark theme (the stored choice is applied before first paint)

#### Scenario: No stored choice follows the OS

- **WHEN** the user has never toggled and the OS prefers dark
- **THEN** the board renders dark; when the OS prefers light, it renders light

#### Scenario: Assistive technology

- **WHEN** a screen reader focuses the theme toggle
- **THEN** it announces its label and pressed state, and it is reachable and operable by keyboard