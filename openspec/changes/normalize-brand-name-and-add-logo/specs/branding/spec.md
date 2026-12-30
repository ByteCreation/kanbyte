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
the former geometric monogram): a FULL wordmark logo and a MINI "Kb" mark, both
set in INTER typeface shipped as OUTLINED vector paths (font-independent — no
runtime webfont), theme-aware ink. Surface assignment: the MINI mark is the
favicon (crisp at 16/32/48); the FULL wordmark is the app header (see the
"Header brand mark" requirement). The favicon set is unchanged by the header
surface.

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

#### Scenario: Surfaces are assigned

- **WHEN** the logo system's surfaces are inspected
- **THEN** the favicon carries the MINI mark and the app header carries the FULL
  wordmark (the favicon set is NOT modified by the header addition — no surface
  swap, no regression)

### Requirement: Header brand mark

Every app page header that carries the standalone brand (Board, Settings) SHALL
show the FULL wordmark logo at the brand-left position: "Kanbyte" ("Kan" 700 +
"byte" 300, single ink, no monogram, no accent bar), delivered as an inline SVG
React component with outlined Inter paths baked in (font-independent). Ink
SHALL follow the app theme: #191C1F light / #E8E6E1 dark via the app's .dark
toggle. The brand <h1> semantics and accessible name "Kanbyte" SHALL be
preserved.

#### Scenario: The header shows the approved wordmark

- **WHEN** the Board or Settings header renders
- **THEN** the brand-left position shows the "Kanbyte" wordmark (Kan 700 /
  byte 300, single ink, no monogram, no bar) — the approved FULL logo form, not
  the mini/favicon mark

#### Scenario: Ink follows the app theme toggle

- **WHEN** the app theme is light or dark
- **THEN** the logo ink is #191C1F / #E8E6E1 respectively (the app's .dark
  toggle drives it — an in-app surface follows the app theme, unlike the
  favicon, which cannot see the app toggle)

#### Scenario: Heading semantics and accessible name survive

- **WHEN** assistive technology or an e2e query inspects the brand position
- **THEN** it is still a level-1 heading with accessible name "Kanbyte" (the
  existing pins survive)

#### Scenario: Setup's welcome heading is not a brand surface

- **WHEN** the Setup wizard header renders
- **THEN** "Welcome to Kanbyte" stays prose (a sentence containing the brand,
  not a brand-mark position) — excluded from this surface (an owner override
  would revisit)

#### Scenario: Crisp at header size

- **WHEN** the wordmark renders at header size
- **THEN** it is crisp (vector outlines — no raster blur)

### Requirement: Brand mark navigation

The header brand mark SHALL be interactive: clicking it navigates to the homepage (`/`, the Board); if already on the homepage, it refreshes the homepage (a DATA REFETCH — `router.reload()`, the Inertia idiom the codebase already uses for post-create refresh, NOT a full browser reload). The `<h1>` heading semantics + accessible name "Kanbyte" SHALL survive (the nav is additive — the existing pins hold); dark-mode correct.

#### Scenario: Clicking the brand mark from another page goes home

- **WHEN** the user clicks the brand mark on a non-homepage page (the Settings header)
- **THEN** the app navigates to the homepage (`/`, the Board)

#### Scenario: Clicking the brand mark on the homepage refreshes it

- **WHEN** the user clicks the brand mark while already on the homepage (the Board)
- **THEN** the homepage refreshes (a data refetch — the page's server state is re-fetched via `router.reload()`; NOT a full browser reload — the recorded choice)

#### Scenario: Heading semantics and accessible name survive the navigation

- **WHEN** the brand mark becomes clickable
- **THEN** it is still a level-1 heading with accessible name "Kanbyte" (the existing pins — settings.spec.ts:46, board.spec.ts:188-195, design-system.spec.ts:171, history-sse.spec.ts:39 — survive; the nav wraps the wordmark additively)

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