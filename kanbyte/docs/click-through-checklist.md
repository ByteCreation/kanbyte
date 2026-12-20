# F-1 click-through checklist (board UI display layer)

Build-plan Phase F gate: "component tests; click-through checklist per
board-ui spec". This checklist maps every **F-1 display element** to its
parity endpoint and verification method. **F-2 extends it** with the stage
controls (Create Spec / Create Tasks / Go / Update / Brief / Green Light /
delete-with-confirmation), the todo pause/message popup, the Review link
channel, the Done-card control rules, and the stall badge (F9).

The full control → endpoint mapping lives in [`parity-matrix.md`](parity-matrix.md);
this document is the F-1 **display-layer** slice plus what is verified how.

## Verification legend

- **cargo** — Rust integration test (`cargo test <name>`), asserted against
  the real SQLite test database through the HTTP surface.
- **build** — `vp build` / `npm run types:check` / `vp check` (frontend
  compiles, types, lints clean).
- **G4** — deferred to the Phase G4 Playwright suite (click-throughs against
  the app AS SERVED — nginx front, no mocked backend). Docker is blocked on
  this host, Playwright browsers are not installed (`.npmrc`
  `ignore-scripts=true`), and `playwright.config.ts` carries no `webServer`
  wiring until E4/G4 — so no browser-level click-through runs in F-1. The
  scaffold's `e2e/app.spec.ts` remains the skipped placeholder.

## Display elements → parity endpoints → verification

| # | Display element (board-ui spec) | Parity endpoint(s) | Verification |
| --- | --- | --- | --- |
| 1 | Board view: six stage columns in pipeline order (Brief, Spec, Tasks, Review, Test, Done — `overall.drawio`), empty columns rendered (R1 / F1) | `GET /api/board` (same assembly — the web handler renders the shared `board_json`) | **cargo**: `board_page::the_board_page_renders_the_six_stage_columns`, `api_board::the_board_groups_tickets_by_stage_in_pipeline_order`; **build**: `Board-B*.js` chunk |
| 2 | Tag filter: agent-generated tags, exact-tag filtering (R1 / F1) | `GET /api/board?tag=` (the page's `/?tag=` runs the same `TicketService::board(tag)` filter; chips list the FULL unfiltered vocabulary) | **cargo**: `board_page::the_tag_filter_narrows_the_board_but_keeps_the_full_vocabulary`, `api_board::the_tag_filter_is_exact_and_agent_generated` |
| 3 | Card anatomy — 2-line truncated agent-generated title (R2 / F2) | `GET /api/tickets/{reference}` (board resource carries `title`) | **build** (line-clamp-2 on the title); **G4** (visual truncation click-through) |
| 4 | Card anatomy — tag meta line (R2 / F2; ticket-lifecycle R3) | board/ticket resource `tags` | **cargo**: `board_page::the_board_page_groups_tickets_and_carries_the_card_data`; **build** |
| 5 | Card anatomy — reference/dependencies element (R2 / F2) | ticket resource `reference` (`KB-{n}`) + the application `DependencyResolver` (todo-level edges — the schema carries dependencies at the todo level; ticket-level reference/dependency columns do not exist) | **cargo**: `board_page::the_board_page_carries_the_todo_rows_keyed_by_ticket` (dependencies prop shape); **G4** (edge rendering with live data) |
| 6 | Card anatomy — Review link under summary (R2 element; R4 channel is F-2) | `POST /api/tickets/{reference}/review-prompt` (F-2) | **build**: marked `data-slot="review-link"` placeholder region present; **G4/F-2**: channel click-through |
| 7 | Card anatomy — truncated stage summary (R2 / F2) | ticket resource `description` (the agent-generated summary) | **build** (line-clamp); **G4** |
| 8 | History dropdown: event timeline + database reference at the bottom (F6; history-and-event-log R2) | `GET /api/tickets/{reference}/history` (fetched on open — read-only, no token ⇒ HumanUi ⇒ tickets:read) | **cargo**: `api_board::history_returns_the_timeline_and_the_database_reference`; **build**: `HistoryDropdown` compiles + lazy-fetch wiring; **G4**: open/close/outside-click click-through |
| 9 | Artifact rows with assigned-agent icons (R2 / F2; artifacts-and-todos R3/R4) | `GET /api/todos` (the page groups the same resource by ticket reference); record-only rows greyed (R3) | **cargo**: `board_page::the_board_page_carries_the_todo_rows_keyed_by_ticket`, `api_todos::the_todo_list_carries_its_ticket_context`; **build** (status icons + greyed record-only rows) |
| 10 | Assigned avatar (R2 / F2) — **gap G4 fallback** | no avatar/identity read surface exists in the data model (documented below) | **build**: `AgentAvatar` initials fallback (deterministic from the agent name) + neutral placeholder glyph for the card-level avatar; **G4**: real avatar source click-through |
| 11 | Done card: database id shown, NO footer controls (R7 display half / F5; ticket-lifecycle R6) | ticket resource `db_id` (present on every ticket; the Done card shows it) | **cargo**: `board_page::the_done_column_carries_the_database_id_for_the_display`, `api_board::done_tickets_stay_fully_queryable`; **build**: Done cards render the `#db_id` row and no `card-footer-controls` slot; **F-2**: interaction-side control suppression |
| 12 | SSE live updates (F7; decision 4) | `GET /api/events/stream` (`update`-named frames, id = global seq, `Last-Event-ID` resume) | **cargo**: `api_events::the_event_stream_opens_as_a_long_lived_response`, `api_events::the_stream_builder_delivers_logged_events_as_sse_frames`; **build**: `useEventStream` hook (native reconnect + `</stream>` backoff reconnect); **G4**: live-update click-through against the nginx-served app (SSE needs `proxy_buffering off` — H1) |
| 13 | New Brief creation affordance (ticket-lifecycle R1: Web UI SHALL create the opening Brief) | `POST /api/tickets` (parity endpoint; no bearer token ⇒ HumanUi ⇒ tickets:write; API group is CSRF-exempt) | **cargo**: `api_tickets::the_ui_path_creates_lists_and_shows_tickets`; **build**: `NewBriefDialog` (title + description → fetch → reload); **G4**: create-a-Brief click-through |

## Decisions recorded in F-1

1. **Welcome page retired.** `GET /` renders the Board page; the scaffold
   Welcome page (`resources/js/pages/Welcome.tsx`, `src/http/handlers/
   welcome.rs`, `tests/welcome.rs`) is deleted — the board IS the
   application's view. No Welcome path remains.
2. **One board assembly.** The API `GET /api/board` handler and the web
   Board page handler share `serializers::board_json` (extracted from the
   API handler; its output is unchanged) — no duplicated board logic
   (decision 9: thin client).
3. **Tag filter = query param, server-side.** `/?tag=…` runs the same
   `TicketService::board(tag)` exact-tag filter as `GET /api/board?tag=`;
   the filter chips list the full unfiltered vocabulary. Client-side
   filtering was rejected (duplicates API logic; diverges from the parity
   surface). The filter survives SSE `router.reload()` (URL is the state).
4. **SSE refresh strategy = debounced `router.reload()`.** Every event-log
   frame can move the board; bursts collapse into one reload (250 ms).
   Inertia v3 `reload()` preserves component state and scroll by default
   (open History dropdowns survive). Targeted client-side state updates were
   rejected: they would duplicate the server-side board assembly (thin
   client — decision 9). Ticketless events (stage-prompt version appends)
   also trigger a reload — harmless (the event frame carries no ticket
   reference; filtering client-side would duplicate event-kind knowledge).
5. **SSE auth.** A plain `EventSource` cannot set headers; the API's
   scoped-token middleware treats a missing bearer token as the HumanUi
   channel (all scopes — tickets:read). Single user, no login (gap G5), so
   this is the intended UI path. The URL is relative (decision 12: no baked
   host/port — works direct-to-binary in dev and through nginx in prod).
6. **New Brief affordance wired (minimal).** ticket-lifecycle R1 gives the
   Web UI creation rights for the opening Brief; without a creation path the
   board is a dead end for humans. The form posts title + description to the
   parity endpoint `POST /api/tickets` (decision 9 — the mutation IS the
   endpoint call). Tags stay agent-generated (R3); references/dependencies
   have no ticket-level columns; F-2 may extend the form.
7. **Gap G4 avatar fallback.** No avatar/agent-identity read surface exists
   in the data model (`assigned_agent` is a name string on todos; there is
   no owning-agent read endpoint). Fallback: deterministic initials avatars
   from the agent name (todo rows) + a neutral placeholder glyph for the
   card-level assigned avatar. G4 wires the real source.
8. **Control slots marked for F-2.** `TicketCard` renders empty, marked
   regions (`data-slot="card-header-controls"`, `data-slot="review-link"`,
   `data-slot="card-footer-controls"`, each `data-filled-by="F-2"`) so F-2
   fills them without reworking the component. Done cards render NO footer
   slot at all (R7 display half). F-1 wires no card mutations — a control
   click does nothing yet (expected).

## F-2 handoff points

- `TicketCard` slots above (header controls, review link, footer controls).
- `TodoRow`: the in-progress status icon is the todo pause/message popup
  trigger (board-ui R6 / F4).
- `Board` page: `NewBriefDialog` is the creation affordance F-2 may extend
  (references/dependencies fields if the schema grows them).
- `docs/parity-matrix.md`: add the F-2 control rows' verification entries to
  this checklist (the forward matrix already maps every F-2 control to its
  parity endpoint).