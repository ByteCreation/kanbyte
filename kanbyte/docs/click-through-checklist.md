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
---

# Phase F-2 — interactive controls (tasks 6.3, 6.4, 6.5, 6.8 + F9)

The F-1 slots are filled: every card control now calls its parity endpoint
(decision 9), and every failure surfaces through ONE error channel — the
action toast stack (`ActionToasts`, fed by `lib/boardActions`; consistent
pattern across all controls). The API stays the source of truth: controls
render from the payload's stage/status (display state), the API enforces the
guards, and refusals (409 Done / 422 guard / 401-403 auth / network) show the
API's message verbatim.

## Control → parity endpoint → verification

| # | Control (board-ui) | Parity endpoint | Guard handling / display state | Verification |
| --- | --- | --- | --- | --- |
| 14 | Green Light (R5) — pending Brief cards; disappears once green-lit (then Create Spec appears) | `POST /api/tickets/{ref}/green-light` | renders only on `stage=brief && status=pending`; the swap to Create Spec comes from the server's status after reload (never a local toggle) | **cargo**: `api_pipeline::the_green_light_gate_records_the_event_and_is_idempotent`; **build**: `ActionButton` wiring; **G4**: click-through |
| 15 | Create Spec (R3) — green-lit Brief cards | `POST /api/tickets/{ref}/create-spec` | renders only on `stage=brief && status=green-lit` (R5's eligibility rule — a pending Brief offers Green Light instead) | **cargo**: `api_pipeline::create_spec_is_gated_without_the_human_green_light`; **G4** |
| 16 | Create Tasks (R3) — non-closed Spec cards | `POST /api/tickets/{ref}/create-tasks` | renders on `stage=spec` while not closed/terminal (the endpoint is ungated) | **cargo**: `api_pipeline::the_chain_flows_from_brief_through_tasks_execution`; **G4** |
| 17 | Go (R3) — pending/in-progress Tasks/Review/Test cards (start/continue) | `POST /api/tickets/{ref}/go` | renders on executable stages while pending/in-progress; in-progress Go is the endpoint's idempotent no-op | **cargo**: `api_pipeline::the_chain_flows_from_brief_through_tasks_execution`; **G4** |
| 18 | Update (R3) — Tasks/Review/Test cards, typed prompt | `POST /api/tickets/{ref}/update-prompt` body `{message}` | `PromptDialog`; not terminal (the endpoint refuses only Done/inactive) | **cargo**: `api_update_prompt::the_update_prompt_channel_logs_the_message_on_the_owning_ticket`; **G4** |
| 19 | Brief action (R3; ticket-lifecycle R7) — Tasks/Review/Test cards, learnings prompt | `POST /api/tickets/{ref}/brief-restart` body `{learnings}` | `PromptDialog` (bodyKey `learnings`); not terminal | **cargo**: `api_pipeline::brief_restart_creates_a_new_brief_seeded_with_learnings`; **G4** |
| 20 | Red X delete (R3; ticket-lifecycle R4) — every non-terminal card | `DELETE /api/tickets/{ref}` | `DeleteControl` confirmation popup: **dismiss (Cancel/outside/Esc) ⇒ NO call, NO event**; confirm ⇒ soft delete + `ticket_soft_deleted` event | **cargo**: `api_tickets::confirmed_soft_delete_is_idempotent_and_restore_returns_active`; **G4** |
| 21 | Review link (R4) — EVERY card incl. Done (documented reading: R4 "every card"; R7 scopes to FOOTER controls; the link sits under the summary) | `POST /api/tickets/{ref}/review-prompt` body `{message}` | `PromptDialog` (link-styled trigger); a Done-card submission is refused by the API (409) — surfaced via the toast channel | **cargo**: `api_tickets::the_review_prompt_channel_logs_the_message`; **G4** |
| 22 | Todo popup — pause (R6) — in-progress todo rows on non-terminal cards | `POST /api/todos/{todo_id}/pause` | pencil icon opens the popup; pause swaps the row icon via the reload (server status is the truth) | **cargo**: `api_todos::pause_requires_in_progress_and_resume_requires_paused`, `contract::the_todo_pause_pilot_ui_and_agent_paths_differ_only_in_actor`; **G4** |
| 23 | Todo popup — resume (R6) — the paused row's pause icon IS the resume control | `POST /api/todos/{todo_id}/resume` | "pressing it again SHALL resume" — one press posts resume; dependency-blocked resumes refuse (422, toasted) | **cargo**: `api_gating::pause_stays_available_while_blocked_but_resume_refuses`; **G4** |
| 24 | Todo popup — send-message (R6) — typed prompt from the in-progress popup | `POST /api/todos/{todo_id}/message` body `{message}` | popup's second mode; delivered to the executing agent (fail-soft), logged `message_injected` | **cargo**: `api_todos::the_send_message_channel_logs_the_prompt`; **G4** |
| 25 | Record-only rows NOT actioned (R3) | n/a | record-only/future/complete rows render WITHOUT triggers (display-only, greyed per R3) | **build**: `TodoRow` trigger conditions; **G4** |
| 26 | Done card — no controls (R7) | n/a | Done cards render NO header controls, NO footer controls, NO todo triggers; db id shown; the Review link + read-only anatomy + History stay (Done stays fully queryable) | **cargo**: `api_pipeline::done_tickets_refuse_every_trigger`, `api_todos::todos_on_done_tickets_are_refused`; **build**: `TicketCard` suppression; **G4** |
| 27 | Stall badge (F9; agent-integration R6) — derived display state, NOT a control | no endpoint — additive board-page prop `stalledTickets` (read via the application supervisor service; `stall_detected` events ride the SSE reloads) | amber pill on cards whose agent run the sweep marked stalled; heartbeat recovery clears it on the next reload | **cargo**: `board_page::the_board_page_flags_tickets_with_stalled_runs_for_the_badge`; **G4** |
| 28 | Error surfacing (all controls) | n/a | one toast channel (`lib/boardActions` → `ActionToasts`): the API's `message`/first validation error verbatim; network fallback text; dialogs stay open on failure | **build**: shared `performAction`; **G4**: refusal click-throughs (409/422) |

## F-2 decisions recorded

1. **Error surface = one toast channel.** Every control failure (409/422/
   401/403/network) reports the API's message through `ActionToasts`
   (bottom-right, auto-dismiss, click-to-dismiss). `NewBriefDialog` migrated
   from its F-1 inline error to the same channel — one consistent pattern.
2. **Control display state comes from the payload only** (stage/status — the
   board resource fields). Green Light hides once green-lit because the
   SPEC says it disappears (R5), and the swap is driven by the server's
   post-action status (a reload), never a local toggle. No other pre-gating:
   closed cards keep Update/Brief/Red X (the endpoints accept them), and the
   Review link stays on Done cards (reading above) with the API's 409
   surfaced on submit.
3. **Done-card policy (R4 vs R7).** R7's requirement text scopes to FOOTER
   controls; its scenario says "no action controls appear". R4 says the
   Review link is on EVERY card. Decision: Done cards lose ALL card controls
   (header stage actions, footer red X, todo popup triggers — the endpoints
   refuse them all with 409 anyway), but KEEP the Review link (under the
   summary, not a footer control; R4's "every card" is unconditional) + the
   read-only anatomy + History (Done tickets stay fully queryable — the
   matrix's History row cites `done_tickets_stay_fully_queryable`). A Done
   Review submission surfaces the API's 409 — the API stays the source of
   truth.
4. **Todo popup mechanics (R6).** In-progress row: pencil = edit control →
   popup [Pause | Send message]. Paused row: the pause icon IS the resume
   control (spec: "pressing it again SHALL resume"). Icon swaps (pencil ↔
   pause) come from the server status after reload — the client never
   optimistically toggles.
5. **Stall badge data source (F9).** Additive board-page prop
   `stalledTickets: string[]` — the board page handler reads the stalled
   runs through the application supervisor service (decision 13; ONE small
   additive read method `AgentSupervisorService::stalled_runs`, no behavior
   change). NO new endpoint (the matrix's F9 row already pins the stall as
   derived display state); SSE `stall_detected`/recovery events trigger the
   debounced reload that picks the badge up.
6. **Playwright click-throughs stay deferred to G4**: no browsers installed,
   `playwright.config.ts` carries no webServer wiring (and is outside the
   F-2 file boundary), and the e2e placeholder is G4's. Endpoint-level
   verification runs through cargo tests + the live smoke below.

## Live smoke (F-2)

Throwaway DB + `kanbyte serve`; every wired endpoint exercised through its
control's code path (the UI calls exactly these): green-light → create-spec
→ create-tasks → go → update-prompt → review-prompt → brief-restart →
DELETE (soft), plus a seeded stalled run → `GET /` carries it in
`stalledTickets`, and a guard refusal (409/422) returns its message in the
error body the toast channel renders. Todo pause/resume/message are covered
at the HTTP surface by `api_todos` (todos are agent-minted; no API create
path — seeding for a live todo click-through belongs to G4's harness).
