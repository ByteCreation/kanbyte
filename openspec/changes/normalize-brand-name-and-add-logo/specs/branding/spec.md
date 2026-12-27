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

Kanbyte SHALL have a brand logo: a clean geometric VECTOR "Kb" monogram (K-cap +
b-lower) authored as SVG in the brand palette (primary blue + zinc, theme-aware),
crisp at favicon sizes (16px legibility is the hard constraint). The logo asset
SHALL live in `public/` (`favicon.svg`). NO header brand mark SHALL be added (not
requested).

#### Scenario: The logo is a vector Kb monogram

- **WHEN** the logo asset is inspected
- **THEN** it is a geometric SVG "Kb" monogram (not AI-generated raster),
  theme-aware, and legible at 16px

#### Scenario: No unprompted header mark

- **WHEN** the board/settings headers render
- **THEN** there is NO new logo mark (the logo is the website icon; a header mark
  was not requested)

### Requirement: Website icon uses the logo

The website icon (favicon) SHALL use the Kb logo. The app head SHALL emit
explicit icon `<link>` tags (SVG primary + PNG fallback + apple-touch-icon). The
existing generic `favicon.ico` placeholder SHALL be replaced with the Kb mark or
kept as a recorded legacy fallback.

#### Scenario: The served head emits the icon links

- **WHEN** the app HTML is served
- **THEN** the head contains explicit icon `<link>` tags pointing at the Kb mark

#### Scenario: The icon is the Kb mark

- **WHEN** the favicon is loaded
- **THEN** it renders the Kb monogram, not the generic placeholder