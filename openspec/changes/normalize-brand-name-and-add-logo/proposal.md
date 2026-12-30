# Proposal — normalize-brand-name-and-add-logo

## Why

The owner issued a **branding directive** (2026-12-27), verbatim:

> "change KanByte to Kanbyte and it's Kb for short (with that capitalisation)
> and create a logo and have the website icon use the icon"

Three parts: (1) normalize the display brand name **"KanByte" → "Kanbyte"**;
(2) establish **"Kb"** (K-cap, b-lower) as the brand's short form; (3) **create
a logo** + make the **website icon (favicon) use it**.

Owner rulings (via coordinator, 2026-12-27):
1. **"Kb" = the BRAND abbreviation ONLY** — it appears in the logo monogram +
   anywhere the brand is abbreviated. Ticket references STAY **"KB-12"** (the
   KB- prefix is NOT touched — no stored-data, probe, pin, or title-reference
   churn).
2. **Logo = a clean geometric VECTOR monogram** ("Kb" mark) authored as SVG in
   the brand palette — **NOT AI-generated raster artwork** (the owner chose the
   vector option: crisp at favicon sizes, theme-aware, tiny).

## What Changes

> **CORRECTION ROUND (2026-12-29, owner sign-off)**: the logo design landed in
> 28df5e3 was REJECTED as "childish"; the signed-off redesign (Inter outlined
> wordmark + "Kb" mini + #2563eb accent bar, theme-aware) folds INTO this change
> as a correction round (design.md D8; tasks.md §8). Brand-name normalization +
> exclusions are UNCHANGED. The spec deltas' logo requirements are rewritten in
> place (still ADDED — the capability is unpromoted).

> **SCOPE EXTENSION (2026-12-29, owner directive)**: the owner now explicitly
> requests the approved logo at the app header LEFT (top bar) — this PROMPTS a
> header brand mark, REVERSING the earlier favicon-only pin. The FULL wordmark
> ("Kanbyte", Kan 700 / byte 300) ships as an inline SVG React component at the
> Board + Settings brand-left positions (app-theme ink); the favicon set is
> UNCHANGED; Setup's welcome heading stays prose (design.md D9; tasks.md §9).

> **NAVIGATION EXTENSION (2026-12-30, owner feedback)**: the owner now wants the
> header brand mark to be CLICKABLE — click → homepage (`/`); if already on the
> homepage → refresh (a data refetch via `router.reload()`, the established
> idiom — not a full browser reload). This makes the D9 header brand mark
> interactive (the h1 semantics + accessible name "Kanbyte" survive; the nav is
> additive). The NEW BRIEF half of the same feedback folds into
> `enforce-config-dependencies-and-first-start-guidance` (design.md D10; tasks.md §10).

- **Brand-name normalization (full consistency).** "KanByte" → "Kanbyte" across
  the FULL rename surface: UI display strings (page titles, headings, dialog
  copy), code comments, product docs (GLOSSARY, AGENT_API, deployment docs),
  openspec spec brand mentions, and e2e display-string pins. **Recommendation:
  FULL consistency** — leaving specs/GLOSSARY saying "KanByte" while the UI says
  "Kanbyte" is exactly the kind of contradiction the reviewer catches.
  **EXCLUSIONS (always stay):** environment-variable identifiers (`KANBYTE_*`),
  the ticket-reference prefix "KB-".
- **Brand short form "Kb".** K-cap + b-lower wherever the brand is abbreviated
  (the logo monogram; the convention is established for any future abbreviation).
- **Brand logo — vector "Kb" monogram** *(superseded by the 2026-12-29
  correction round — D8; the favicon-only scope further superseded by D9 —
  header mark now requested)*. A clean geometric SVG monogram in the
  brand palette (primary blue + zinc, theme-aware), crisp at 16px (favicon
  legibility is the hard constraint). Authored by the builder; lives in `public/`
  (`favicon.svg`). **NO header brand mark** (not requested — the owner asked for
  a logo + website icon, not a header mark).
- **Website icon uses the logo.** The app head (`resources/views/app.html` —
  currently has **NO icon `<link>` at all**; the browser falls back to a generic
  `favicon.ico` placeholder) emits explicit icon `<link>` tags (SVG primary +
  PNG fallback + apple-touch-icon) pointing at the Kb mark.
- **Brand mark navigation.** The header brand mark (D9's Board + Settings wordmark)
  becomes interactive: click → homepage (`/`); on the homepage → refresh (a data
  refetch — `router.reload()`, the established idiom; NOT a full browser reload).
  The h1 heading semantics + accessible name "Kanbyte" survive (the nav wraps the
  wordmark additively — the four e2e pins hold); dark-mode correct (design.md D10).

## Impact

- **Capabilities**: a NEW `branding` capability (ADDED-only — the known-clean
  pattern; no stacking).
  - `branding` (NEW): FIVE ADDED requirements — brand name + short form (casing +
    scope + exclusions); brand logo (vector Kb monogram — superseded by the
    2026-12-29 correction round, D8); header brand mark (D9 — the FULL wordmark at
    Board + Settings, app-theme ink, h1 semantics + accessible name); website icon
    (favicon integration); brand mark navigation (D10 — click → homepage, on the
    homepage → data refetch).
  - **No MODIFIED deltas needed.** The 20 "KanByte" mentions across the 6 main
    specs (agent-integration 12, board-ui 2, pipeline-orchestration 2,
    e2e-flow-suite 2, history-and-event-log 1, ticket-lifecycle 1) are ALL
    product-name **PROSE** ("the owning KanByte agent", "KanByte SHALL…", "the
    KanByte brand title") — **ZERO literal display-string pins** (no
    `SHALL display "KanByte"`). So no spec-vs-spec contradiction arises from the
    global casing requirement; the prose mentions are updated by the mechanical
    rename, not by MODIFIED deltas. (This is the D4b-lesson check, done up front.)
- **Rename surface + exclusions** (design.md records the full map):
  - SURFACE: UI strings (resources/js ~10 display + 4 comments), src comments
    (event_log.rs, agent_integration.rs, delivery.rs, live_spawn.rs, agent.rs),
    tests (pipeline_engine 12, contract 12, artifact_service 5, api_tickets 5,
    opencode.rs), e2e pins (settings.spec.ts 8 display-string pins — they MUST
    follow or the suite breaks), docs (GLOSSARY 19, AGENT_API 6, DEPLOYMENT,
    parity-matrix, click-through-checklist), openspec spec prose (20).
  - EXCLUSIONS: env vars `KANBYTE_ENV` / `KANBYTE_SEED_TOKEN` /
    `KANBYTE_LIVE_SPAWN` / `KANBYTE_HIGH_THINKING` / `KANBYTE_API_BASE` /
    `KANBYTE_AGENT` / `KANBYTE_SHIM_QUIET` (identifiers, not display brand); the
    ticket-reference prefix "KB-" (owner ruling — ticket refs stay "KB-12").
- **Session-title DECIDE (reviewer).** The lifetime owning session is named
  `{ref} KANBYTE` (e.g. "KB-7 Brief KANBYTE" — agent.rs `owning_session_name` +
  opencode.rs tests), user-visible in the OpenCode session list. DECIDE: follow
  the new casing ("KB-7 Brief Kanbyte") for brand consistency? The stray probe
  keys on the KB- REFERENCE prefix, so title-brand casing does NOT affect probes;
  e2e pins asserting the title must follow if renamed. **Recommendation: FOLLOW.**
- **GLOSSARY DECIDE (reviewer).** New entries for the short form "Kb" + the
  logo/monogram. The EXISTING brand entries' casing ("KanByte agent", "KanByte
  modes", + 17 mentions): in-place correction (a glossary describes the CURRENT
  brand) vs supersession note. **Recommendation: in-place + a note that the
  rename happened.** Reviewer adjudicates.
- **Src touched → cargo gates required** (unlike the frontend-only design-system
  change): src comments + tests + (if the session-title DECIDE is "follow") the
  `owning_session_name` function. **E-gate still OUT** (no endpoint/wire/scope/
  event change — the session title is an internal value; parity-matrix +
  AGENT_API surfaces untouched).
- **No migrations** (branding/docs/assets only).
- **Brand mark navigation (D10) is FRONTEND-ONLY** — `Board.tsx` + `Settings.tsx`
  (the two `<h1><BrandLogo /></h1>` brand surfaces) gain the click behavior
  (refresh via `router.reload()` on the homepage; navigate to `/` elsewhere). The
  h1 semantics + accessible name "Kanbyte" + the four e2e pins (settings.spec.ts:46,
  board.spec.ts:188-195, design-system.spec.ts:171, history-sse.spec.ts:39) SURVIVE
  (the nav wraps additively — no pin edited). NEW e2e legs (additive, spawn-off):
  Settings logo click → navigates to `/`; Board logo click → refreshes (data
  refetch). GLOSSARY: append a nav note to the "Brand logo" entry (add-only — the
  §9.5 supersession-note pattern). E-gate OUT (no src/ Rust — frontend-only).
- **Promotion order** (for the coordinator): branding is **SIXTH** — redesign →
  add-stage-prompt-files → refine-settings-ux → stage-models → design-system →
  THIS. Never promote unprompted (owner-gated).
- **Standing rules held**: planning-only (openspec artifacts + validation; no
  app code/tests/docs outside `openspec/`); NOT committed; no live agents; dev
  :8000 + live_spawn gate untouched; scheduler OFF; strays 0/0 (builder lane).