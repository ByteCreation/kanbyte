# Tasks — normalize-brand-name-and-add-logo

## 1. Brand-name normalization — UI + comments (resources/js)

- [ ] 1.1 Rename the UI display strings: Board.tsx:109 ("KanByte Board" →
  "Kanbyte Board"), :118 (h1 "KanByte" → "Kanbyte") — post-§9 drift from
  :110/:119, strings intact; Settings.tsx:832 (dialog
  "KanByte offers no undo" → "Kanbyte offers no undo"), :1338 (Head "KanByte
  Settings" → "Kanbyte Settings"), :1347 (h1 → "Kanbyte"); Setup.tsx:175 (Head
  "KanByte Setup" → "Kanbyte Setup"), :179 (h1 "Welcome to KanByte" → "Welcome
  to Kanbyte"), :381 ("KanByte API" → "Kanbyte API"); TicketCard.tsx:276 (heading
  "…owning KanByte agent" → "…owning Kanbyte agent").
- [ ] 1.2 Rename the code comments: Settings.tsx:63/:1343, TicketCard.tsx:34/:269
  ("KanByte" → "Kanbyte").
- [ ] 1.3 Verify the EXCLUSIONS are untouched: env vars (`KANBYTE_*`), the KB-
  ticket prefix. (No "KanByte" → "Kanbyte" in those.)

## 2. Brand-name normalization — src + tests + session title

- [ ] 2.1 Rename the src comments + LOG messages: event_log.rs,
  agent_integration.rs:417, delivery.rs, live_spawn.rs:944, agent.rs doc
  comments (:152-153/:488) ("KanByte" → "Kanbyte" in prose). LOG messages are
  the same class as comments (developer-facing prose). NOTE: live_spawn.rs:944
  keeps the env-var NAME `KANBYTE_SEED_TOKEN` (identifier exclusion) — only the
  brand prose "KanByte API" renames.
- [ ] 2.2 Rename the test display strings: pipeline_engine (12), contract (12),
  artifact_service (5), api_tickets (5 — incl. :273 "review prompt to the
  owning KanByte agent: …").
- [ ] 2.3 SESSION TITLE (D3 ADJUDICATED: FOLLOW): change
  `owning_session_name` (agent.rs:156-157) `format!("{reference} KANBYTE")` →
  `{ref} Kanbyte` + the domain pins (agent.rs:490 + :590 assert "KB-7
  KANBYTE"; plus the THIRD fixture pin agent.rs:687 — herdr session-list)
  + doc comments (:152-153/:488) + the GLOSSARY `{ref} KANBYTE` mention. The `opencode.rs:201-242` "KB-7 Brief KANBYTE" strings are MOCK
  FIXTURES (arbitrary session names, NOT the domain function) — they may stay OR
  follow for consistency (builder's call); implement per the FUNCTION. (The
  stray probe keys on the KB- prefix either way — unaffected.)
- [ ] 2.4 R1a EXCLUDE — verify UNTOUCHED: the event-actor wire identifier
  `Actor::KanByteAgent => "KanByte agent"` (event_log.rs:28) + its parsers
  (scoped_token_auth.rs:62, sqlite/events.rs:45) + the test pin
  (event_log.rs:442) + the contract-test assertions. This is a parity-documented
  WIRE identifier (parity-matrix.md:27-28), NOT the display brand — the
  history-dropdown actor label is a wire value rendered as-is. (Renaming it
  would flip the E-gate to IN — out of scope.)
- [ ] 2.5 R1b RENAME — settings label: `Self::KanbyteApiBase => "KanByte API
  base"` (settings.rs:257) → "Kanbyte API base" (server-generated display label;
  wire SHAPE unchanged — the `label` field stays a string). Verify whether any
  parity/e2e test asserts the exact value (follow if so).
- [ ] 2.6 R1c RENAME — console setup output (console/setup.rs:29/141/148):
  "KanByte setup" / "KanByte API" / "KanByte setup complete" → "Kanbyte"
  (user-facing CLI text; no wire/data implications).
- [ ] 2.7 Extension literals (coordinator addendum — ALL RENAME):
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

- [ ] 3.1 Author the SVG "Kb" monogram (`public/favicon.svg`): geometric K-cap +
  b-lower, brand palette (primary blue + zinc, theme-aware / currentColor),
  crisp at 16px (favicon legibility is the hard constraint). Builder authors the
  geometry.
- [ ] 3.2 Generate the PNG fallback + apple-touch-icon from the monogram (as
  cheap).
- [ ] 3.3 Verify NO header brand mark is added (not requested — the logo is the
  favicon; a reusable Logo component is NOT warranted for now).

## 4. Website icon (favicon) integration

- [ ] 4.1 Add explicit icon `<link>` tags to `resources/views/app.html` head:
  SVG primary (`<link rel="icon" type="image/svg+xml" href="/favicon.svg">`) +
  PNG fallback + apple-touch-icon.
- [ ] 4.2 Handle the existing `public/favicon.ico` (generic placeholder): REPLACE
  with the Kb mark at ico sizes OR keep as a legacy fallback — RECORD the
  decision (design.md D5).
- [ ] 4.3 Verify the served head emits the icon links (e2e pin if cheap).

## 5. Docs + GLOSSARY + spec prose

- [ ] 5.1 GLOSSARY: add the new entries (short form "Kb" + logo/monogram).
- [ ] 5.2 GLOSSARY existing brand entries (D6 ADJUDICATED): in-place correction
  ("KanByte" → "Kanbyte" — spelling corrections, referent unchanged) + a NEW
  "Brand name" entry recording the rename (date + old spelling + the "Kb" short
  form — preserves the history, add-only SPIRIT).
- [ ] 5.3 Rename the docs: AGENT_API.md (6), DEPLOYMENT.md, parity-matrix.md,
  click-through-checklist.md ("KanByte" → "Kanbyte"; env vars + KB- untouched).
- [ ] 5.4 Rename the openspec spec brand mentions (20 prose across 6 specs —
  agent-integration, board-ui, pipeline-orchestration, e2e-flow-suite,
  history-and-event-log, ticket-lifecycle). These are PROSE updates (mechanical
  rename), NOT MODIFIED deltas (design.md D1).

## 6. e2e pins

- [ ] 6.1 Update the e2e display-string pins: settings.spec.ts (8 pins asserting
  "KanByte" display strings — they MUST follow the rename or the suite breaks).
- [ ] 6.2 Update the session-title pins per the D3 ruling (FOLLOW): the domain
  pins agent.rs:490 + :590 ("KB-7 KANBYTE" → "KB-7 Kanbyte"); the third fixture
  pin agent.rs:687 (herdr session-list) follows the builder's sweep; the
  opencode.rs mock fixtures may stay OR follow (builder's call — not the
  domain function).
- [ ] 6.3 Update the tickets.rs:148 event-content pins (R1 extension item 5):
  tests/api_tickets.rs:273 + e2e/controls.spec.ts:186 ("review prompt to the
  owning KanByte agent: …" → "…Kanbyte agent: …"). CONFIRMED BY SPEC-REVIEWER
  (unconditional green light — design.md D2-R1).

## 7. Gates

- [ ] 7.1 `cargo fmt` + `cargo clippy --all-targets` + `cargo test --all` green
  (SRC touched: comments + tests + session title per D3 — cargo IS required,
  unlike the frontend-only design-system change). `parity_matrix_coverage`
  unchanged (E-gate OUT — no endpoint/wire change).
- [ ] 7.2 `npm run types:check` + `npm run check` + `npm run build` clean (e2e
  serves from `public/build` — build before Playwright).
- [ ] 7.3 Playwright spawn-off green (the updated display-string pins + no
  regression); strays 0/0 before AND after.
- [ ] 7.4 `openspec validate --all --strict` green (16 items — 10 main specs + 6
  active changes; the NEW `branding` capability adds one).
- [ ] 7.5 No live agents spawned; dev :8000 + live_spawn gate untouched during
  gates; scheduler sweep OFF.

## Promotion note (for the coordinator)

STRICT promotion order: `redesign-single-ticket-lifecycle` FIRST →
`add-stage-prompt-files` SECOND → `refine-settings-ux-and-prompt-variables`
THIRD → `refine-settings-prompts-and-stage-models` FOURTH →
`establish-design-system-and-ui-consistency` FIFTH → THIS change SIXTH. Never
promote unprompted (owner-gated milestone).