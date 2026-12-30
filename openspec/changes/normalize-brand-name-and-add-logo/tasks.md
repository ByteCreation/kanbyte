# Tasks — normalize-brand-name-and-add-logo

## 1. Brand-name normalization — UI + comments (resources/js)

- [x] 1.1 Rename the UI display strings: Board.tsx:109 ("KanByte Board" →
  "Kanbyte Board"), :118 (h1 "KanByte" → "Kanbyte") — post-§9 drift from
  :110/:119, strings intact; Settings.tsx:832 (dialog
  "KanByte offers no undo" → "Kanbyte offers no undo"), :1338 (Head "KanByte
  Settings" → "Kanbyte Settings"), :1347 (h1 → "Kanbyte"); Setup.tsx:175 (Head
  "KanByte Setup" → "Kanbyte Setup"), :179 (h1 "Welcome to KanByte" → "Welcome
  to Kanbyte"), :381 ("KanByte API" → "Kanbyte API"); TicketCard.tsx:276 (heading
  "…owning KanByte agent" → "…owning Kanbyte agent").
- [x] 1.2 Rename the code comments: Settings.tsx:63/:1343, TicketCard.tsx:34/:269
  ("KanByte" → "Kanbyte").
- [x] 1.3 Verify the EXCLUSIONS are untouched: env vars (`KANBYTE_*`), the KB-
  ticket prefix. (No "KanByte" → "Kanbyte" in those.)

## 2. Brand-name normalization — src + tests + session title

- [x] 2.1 Rename the src comments + LOG messages: event_log.rs,
  agent_integration.rs:417, delivery.rs, live_spawn.rs:944, agent.rs doc
  comments (:152-153/:488) ("KanByte" → "Kanbyte" in prose). LOG messages are
  the same class as comments (developer-facing prose). NOTE: live_spawn.rs:944
  keeps the env-var NAME `KANBYTE_SEED_TOKEN` (identifier exclusion) — only the
  brand prose "KanByte API" renames.
- [x] 2.2 Rename the test display strings: pipeline_engine (12), contract (12),
  artifact_service (5), api_tickets (5 — incl. :273 "review prompt to the
  owning KanByte agent: …").
- [x] 2.3 SESSION TITLE (D3 ADJUDICATED: FOLLOW): change
  `owning_session_name` (agent.rs:156-157) `format!("{reference} KANBYTE")` →
  `{ref} Kanbyte` + the domain pins (agent.rs:490 + :590 assert "KB-7
  KANBYTE"; plus the THIRD fixture pin agent.rs:687 — herdr session-list)
  + doc comments (:152-153/:488) + the GLOSSARY `{ref} KANBYTE` mention. The `opencode.rs:201-242` "KB-7 Brief KANBYTE" strings are MOCK
  FIXTURES (arbitrary session names, NOT the domain function) — they may stay OR
  follow for consistency (builder's call); implement per the FUNCTION. (The
  stray probe keys on the KB- prefix either way — unaffected.)
- [x] 2.4 R1a EXCLUDE — verify UNTOUCHED: the event-actor wire identifier
  `Actor::KanByteAgent => "KanByte agent"` (event_log.rs:28) + its parsers
  (scoped_token_auth.rs:62, sqlite/events.rs:45) + the test pin
  (event_log.rs:442) + the contract-test assertions. This is a parity-documented
  WIRE identifier (parity-matrix.md:27-28), NOT the display brand — the
  history-dropdown actor label is a wire value rendered as-is. (Renaming it
  would flip the E-gate to IN — out of scope.)
- [x] 2.5 R1b RENAME — settings label: `Self::KanbyteApiBase => "KanByte API
  base"` (settings.rs:257) → "Kanbyte API base" (server-generated display label;
  wire SHAPE unchanged — the `label` field stays a string). Verify whether any
  parity/e2e test asserts the exact value (follow if so).
- [x] 2.6 R1c RENAME — console setup output (console/setup.rs:29/141/148):
  "KanByte setup" / "KanByte API" / "KanByte setup complete" → "Kanbyte"
  (user-facing CLI text; no wire/data implications).
- [x] 2.7 Extension literals (coordinator addendum — ALL RENAME):
  agent_supervisor.rs:70 (`nudge_prompt()`: "KanByte supervisor: …" —
  session-facing prompt, no pins); live_spawn.rs:939 (spawn prompt header: "You
  are the owning KanByte agent for ticket … KanByte API: …" — session-facing);
  tickets.rs:148 (`message_injected` event content: "review prompt to the owning
  KanByte agent: {message}" — DISPLAY prose, not a parsed channel; old stored
  events keep the old text — prose-only, no migration; the 2 pins follow per
  6.3; the parity-matrix.md:53 parenthetical follows per 5.3). **tickets.rs:148
  CONFIRMED BY SPEC-REVIEWER** (unconditional green light — FREE-TEXT event
  content, NOT a parsed channel; the parity parenthetical is a DOC SYNC, E-gate
  stays OUT; prose-only stored-data touch — design.md D2-R1).

## 3. Brand logo — vector "Kb" monogram

- [x] 3.1 Author the SVG "Kb" monogram (`public/favicon.svg`): geometric K-cap +
  b-lower, brand palette (primary blue + zinc, theme-aware / currentColor),
  crisp at 16px (favicon legibility is the hard constraint). Builder authors the
  geometry.
- [x] 3.2 Generate the PNG fallback + apple-touch-icon from the monogram (as
  cheap).
- [x] 3.3 Verify NO header brand mark is added (not requested — the logo is the
  favicon; a reusable Logo component is NOT warranted for now).

## 4. Website icon (favicon) integration

- [x] 4.1 Add explicit icon `<link>` tags to `resources/views/app.html` head:
  SVG primary (`<link rel="icon" type="image/svg+xml" href="/favicon.svg">`) +
  PNG fallback + apple-touch-icon.
- [x] 4.2 Handle the existing `public/favicon.ico` (generic placeholder): REPLACE
  with the Kb mark at ico sizes OR keep as a legacy fallback — RECORD the
  decision (design.md D5).
- [x] 4.3 Verify the served head emits the icon links (e2e pin if cheap).

## 5. Docs + GLOSSARY + spec prose

- [x] 5.1 GLOSSARY: add the new entries (short form "Kb" + logo/monogram).
- [x] 5.2 GLOSSARY existing brand entries (D6 ADJUDICATED): in-place correction
  ("KanByte" → "Kanbyte" — spelling corrections, referent unchanged) + a NEW
  "Brand name" entry recording the rename (date + old spelling + the "Kb" short
  form — preserves the history, add-only SPIRIT).
- [x] 5.3 Rename the docs: AGENT_API.md (6), DEPLOYMENT.md, parity-matrix.md,
  click-through-checklist.md ("KanByte" → "Kanbyte"; env vars + KB- untouched).
- [x] 5.4 Rename the openspec spec brand mentions (20 prose across 6 specs —
  agent-integration, board-ui, pipeline-orchestration, e2e-flow-suite,
  history-and-event-log, ticket-lifecycle). These are PROSE updates (mechanical
  rename), NOT MODIFIED deltas (design.md D1).

## 6. e2e pins

- [x] 6.1 Update the e2e display-string pins: settings.spec.ts (8 pins asserting
  "KanByte" display strings — they MUST follow the rename or the suite breaks).
- [x] 6.2 Update the session-title pins per the D3 ruling (FOLLOW): the domain
  pins agent.rs:490 + :590 ("KB-7 KANBYTE" → "KB-7 Kanbyte"); the third fixture
  pin agent.rs:687 (herdr session-list) follows the builder's sweep; the
  opencode.rs mock fixtures may stay OR follow (builder's call — not the
  domain function).
- [x] 6.3 Update the tickets.rs:148 event-content pins (R1 extension item 5):
  tests/api_tickets.rs:273 + e2e/controls.spec.ts:186 ("review prompt to the
  owning KanByte agent: …" → "…Kanbyte agent: …"). CONFIRMED BY SPEC-REVIEWER
  (unconditional green light — design.md D2-R1).

## 7. Gates

- [x] 7.1 `cargo fmt` + `cargo clippy --all-targets` + `cargo test --all` green
  (SRC touched: comments + tests + session title per D3 — cargo IS required,
  unlike the frontend-only design-system change). `parity_matrix_coverage`
  unchanged (E-gate OUT — no endpoint/wire change).
- [x] 7.2 `npm run types:check` + `npm run check` + `npm run build` clean (e2e
  serves from `public/build` — build before Playwright).
- [x] 7.3 Playwright spawn-off green (the updated display-string pins + no
  regression); strays 0/0 before AND after.
- [x] 7.4 `openspec validate --all --strict` green (16 items — 10 main specs + 6
  active changes; the NEW `branding` capability adds one).
- [x] 7.5 No live agents spawned; dev :8000 + live_spawn gate untouched during
  gates; scheduler sweep OFF.

## 8. Correction round — logo redesign (owner sign-off 2026-12-29; design.md D8)

- [x] 8.1 Author the signed-off logo assets: Inter OUTLINED to SVG paths (no
  webfont dependency). `public/favicon.svg` = the MINI mark ("Kb": K 700 +
  b 300 + ONE #2563eb accent underline bar); theme-aware (light ink #191C1F /
  dark ink #E8E6E1, same bar). Record the dark-version mechanism (design.md D8
  DECIDE). Rebuild `favicon.ico` (16/32/48), `favicon-32x32.png`,
  `apple-touch-icon.png` from the new mini. The full wordmark ("Kan" 700 +
  "byte" 300, single ink, no bar) ships ONLY where a brand mark is placed —
  current scope is FAVICON-ONLY; no header mark unprompted. The head `<link>`
  tags (resources/views/app.html) keep the same hrefs (the
  board.spec.ts:26-32 pins survive).
- [x] 8.2 GLOSSARY.md: supersession note on the "Brand logo" entry (the
  hand-authored geometric monogram rejected/superseded by the signed-off
  redesign — add-only: append, do NOT delete). Verify "Brand name" +
  "Website icon" remain accurate.
- [x] 8.3 Verify the EXCLUSIONS are untouched (event-actor wire value
  "KanByte agent", the KB- prefix, KANBYTE_* env) — asset-only round, ZERO
  src/; re-run the gate (cargo NOT required — E-gate OUT).
- [x] 8.4 Rebuild the frontend bundle + re-run the Playwright pin
  (board.spec.ts:26-32). Strays 0/0 before/after.

## 9. Header brand mark (owner directive 2026-12-29; design.md D9)

- [x] 9.1 Build the BrandLogo inline-SVG React component: outline the Inter
  wordmark ("Kanbyte", Kan 700 + byte 300) to vector paths (builder generates
  the path data — font-independent, same outlined approach as the favicon);
  single ink, NO monogram, NO bar; app-theme ink #191C1F light / #E8E6E1 dark
  via the app's .dark toggle (NOT OS prefers-color-scheme — inline SVG in the
  DOM follows the app theme); accessible (role="img" aria-label="Kanbyte" or
  sr-only text — builder's recorded choice); crisp at header size. Record the
  ink-plumbing decision (no ink token exists — bake the approved hexes;
  --kb-primary is the accent, not the ink).
- [x] 9.2 Wire into the brand-left positions: Board.tsx:118 + Settings.tsx:1357
  (replace the standalone `<h1>Kanbyte</h1>` text with an h1 CONTAINING the
  logo; heading level + accessible name "Kanbyte" preserved — the h1 element
  must stay for board.spec.ts:188-195 + design-system.spec.ts:171). Setup
  EXCLUDED (prose welcome heading — setup.spec.ts:69 pin survives; owner
  override would revisit).
- [x] 9.3 Verify the e2e pins survive: settings.spec.ts:46 (heading 'Kanbyte'
  level 1), board.spec.ts:188-195 (h1 = brand in the order test),
  design-system.spec.ts:171 (h1 click), setup.spec.ts:69 (Welcome to Kanbyte),
  board.spec.ts:26-32 (favicon links — untouched). Update a pin ONLY if a
  semantic legitimately changed (none should).
- [x] 9.4 FAVICON SET UNCHANGED: the four 4fd508e assets (favicon.svg,
  favicon.ico, favicon-32x32.png, apple-touch-icon.png) stay byte-identical —
  the header mark is an ADDITIONAL surface (verify sha256 before/after).
  RECONCILIATION (2026-12-29, builder + Builder Reviewer): the owner-directed
  favicon-fidelity correction (post-§8-verdict) rebuilds these four assets
  from sign-off-PNG pixel measurements as a SEPARATE file-disjoint track;
  this clause's byte-identity intent held for the header-mark track — §9
  added ZERO favicon changes (file-separation verified at the reviewer's
  gate re-run). The fidelity track is the owner's explicit post-verdict
  supersession of byte-identity, recorded here rather than silently
  contradicting 9.4.
- [x] 9.5 GLOSSARY.md: APPEND a header-surface note to the "Brand logo" entry
  (add-only — do NOT delete; the §8 supersession note stays). The entry currently
  ENDS with "Favicon-only scope kept (no header mark)." — the appended note MUST
  EXPLICITLY supersede that clause with a dated note mirroring the §8
  supersession-note pattern: "SUPERSEDED 2026-12-29 (owner directive / D9):
  header brand mark now requested — the favicon-only scope above no longer
  holds; the FULL wordmark logo is the header/brand-left surface (Board +
  Settings, inline SVG React component, app-theme ink #191C1F/#E8E6E1); the
  favicon set is unchanged; Setup's welcome heading stays prose."
- [x] 9.6 Verify the EXCLUSIONS are untouched (event-actor wire value
  "KanByte agent", KB- prefix, KANBYTE_* env). Frontend-only (resources/js) —
  ZERO src/ Rust, E-gate OUT, cargo NOT required.
- [x] 9.7 Gates: npm types:check + check + build clean; Playwright spawn-off
  green; strays 0/0 before AND after; `openspec validate --all --strict` 17/17.

## 10. Brand mark navigation (owner feedback 2026-12-30; design.md D10)

Owner feedback: the header brand mark becomes clickable — click → homepage (`/`);
on the homepage → refresh (a data refetch via `router.reload()`, the established
idiom — NOT a full browser reload). FRONTEND-ONLY: npm build + Playwright apply;
E-gate OUT (no src/ Rust). The h1 semantics + accessible name "Kanbyte" + the four
e2e pins SURVIVE (the nav wraps additively — no pin edited).

- [ ] 10.1 **Make the brand mark clickable on BOTH surfaces** — `Board.tsx:135`
  (homepage: click → refresh via `router.reload()`) + `Settings.tsx:1915` (click →
  navigate home `/`). Generic rule: if on `/`, refresh; else navigate to `/`. The
  mechanism (an `<a href="/">` inside the existing h1 vs a button + `router.visit`)
  is the builder's call — the h1 element + the sr-only "Kanbyte" span STAY (the
  heading level + accessible name survive). Dark-mode correct.
- [ ] 10.2 **Verify the pins survive** — the brand position is STILL a level-1
  heading with accessible name "Kanbyte"; the four e2e pins (settings.spec.ts:46,
  board.spec.ts:188-195, design-system.spec.ts:171, history-sse.spec.ts:39) pass
  UNEDITED (the BrandLogo comment's history-sse.spec.ts:39 warning is the
  cautionary precedent — no pin is edited).
- [ ] 10.3 **GLOSSARY.md** — APPEND a navigation note to the "Brand logo" entry
  (add-only — the §8/§9.5 supersession-note pattern): the header brand mark is
  clickable (click → homepage; on the homepage → data refetch). Do NOT delete the
  existing entry text.
- [ ] 10.4 **e2e legs** (additive; spawn-off; strays 0/0): Settings logo click →
  navigates to `/` (the Board); Board logo click → refreshes (a data refetch —
  the page's server state re-fetches; observable per the builder's harness). No
  agent launches (live_spawn seeded true — CAUTION).
- [ ] 10.5 Gates: npm types:check + check + build clean; Playwright spawn-off green;
  strays 0/0 before AND after; `openspec validate --all --strict` green; E-gate OUT
  (frontend-only — cargo NOT required).

## Promotion note (for the coordinator)

STRICT promotion order: `redesign-single-ticket-lifecycle` FIRST →
`add-stage-prompt-files` SECOND → `refine-settings-ux-and-prompt-variables`
THIRD → `refine-settings-prompts-and-stage-models` FOURTH →
`establish-design-system-and-ui-consistency` FIFTH → THIS change SIXTH. Never
promote unprompted (owner-gated milestone).