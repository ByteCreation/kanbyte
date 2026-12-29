# Spec Delta

## ADDED Requirements

### Requirement: Brand name and short form

The display brand name SHALL be "Kanbyte" (K-cap, lowercase rest) — never
"KanByte"; the brand abbreviation SHALL be "Kb" (K-cap, b-lower).
Normalization spans the full surface: UI strings, code comments, log messages,
product docs, spec mentions, e2e pins, and user-facing string literals.
EXCLUSIONS (identifiers, unchanged): env-var names (`KANBYTE_*`), the
ticket-reference prefix "KB-", and the event-actor wire identifier (design.md
D2 lists the full set).

#### Scenario: The UI displays the normalized brand

- **WHEN** any page renders the brand (a title, heading, or dialog copy)
- **THEN** it reads "Kanbyte" (and "Kb" where the brand is abbreviated), never
  "KanByte"

#### Scenario: The ticket prefix is untouched

- **WHEN** a ticket reference renders
- **THEN** it stays "KB-12" (the KB- prefix is NOT renamed — no stored-data,
  probe, pin, or title-reference churn)

#### Scenario: Env-var identifiers are untouched

- **WHEN** an environment variable is referenced
- **THEN** it stays `KANBYTE_*` (an identifier, not the display brand)

#### Scenario: The event-actor wire identifier is untouched

- **WHEN** an event's actor channel renders (e.g. the history-dropdown label)
- **THEN** it stays "KanByte agent" — the `Actor::KanByteAgent` wire value
  (parity-documented, parsed, stored) is rendered as-is; renaming it is a
  separate wire-behavior change, out of scope here

### Requirement: Brand logo

Kanbyte SHALL have a brand logo system (owner sign-off 2026-12-29, superseding
the former geometric-monogram design): a FULL wordmark logo and a MINI "Kb"
favicon mark, both set in INTER typeface shipped as OUTLINED vector paths
(font-independent — no runtime webfont), theme-aware ink, crisp at 16/32/48.
NO header brand mark SHALL be added unprompted (favicon-only scope).

#### Scenario: The full logo is the wordmark

- **WHEN** the full logo is inspected
- **THEN** it is "Kanbyte" with "Kan" weight 700 + "byte" weight 300, single
  ink, NO monogram and NO accent bar — Inter outlined, font-independent

#### Scenario: The mini logo is the Kb mark with one accent bar

- **WHEN** the mini (favicon) logo is inspected
- **THEN** it is "Kb" with K weight 700 + b weight 300 plus ONE accent
  underline bar in #2563eb — Inter outlined, font-independent

#### Scenario: Ink is theme-aware

- **WHEN** the logo renders on light or dark
- **THEN** ink is #191C1F (light) / #E8E6E1 (dark); one light version + one
  dark counterpart; the #2563eb bar is identical in both

#### Scenario: The logo is legible at favicon sizes

- **WHEN** the mark is rendered at 16/32/48 px
- **THEN** it is crisp and legible (16px is the hard constraint)

#### Scenario: No unprompted header mark

- **WHEN** the board/settings headers render
- **THEN** there is NO new logo mark (the logo is the website icon; a header
  mark was not requested)

### Requirement: Website icon uses the logo

The website icon (favicon) SHALL use the MINI mark of the logo system (the "Kb"
monogram + accent bar). The app head SHALL emit explicit icon `<link>` tags for
the SVG/PNG/apple-touch assets (`favicon.svg`, `favicon-32x32.png`,
`apple-touch-icon.png`); `public/favicon.ico` (16/32/48) serves as the implicit
browser fallback. The former generic `favicon.ico` placeholder SHALL be replaced
with the mini mark.

#### Scenario: The served head emits the icon links

- **WHEN** the app HTML is served
- **THEN** the head contains explicit icon `<link>` tags pointing at the mini
  mark assets

#### Scenario: The icon is the mini mark

- **WHEN** the favicon is loaded
- **THEN** it renders the "Kb" mini mark (700/300 + #2563eb accent bar), not
  the generic placeholder