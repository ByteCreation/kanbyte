# F-1 click-through checklist (board UI display layer)

Build-plan Phase F gate: "component tests; click-through checklist per
board-ui spec". This checklist maps every **F-1 display element** to its
parity endpoint and verification method. **F-2 extends it** with the stage
controls (Create Spec / Create Tasks / Go / Update / Brief / Green Light /
delete-with-confirmation), the todo pause/message/description popup, the
Review button channel, the Done-card control rules, and the stall badge
(F9).

The full control → endpoint mapping lives in [`parity-matrix.md`](parity-matrix.md);
this document is the F-1 **display-layer** slice plus what is verified how.

**Header order (reorder-board-header).** The board header lays out its controls
left to right — Kanbyte brand, Live connection indicator, New Brief creation
affordance, tag filter (All + the tag pills) — then right-aligned: the theme
toggle, then the settings gear at the furthest-right position. The reorder is
PURE repositioning: every control keeps its endpoint mapping, labels, `aria-*`
attributes, and test ids (the rows below are unchanged); the header keeps its
`flex-wrap` behavior (narrow viewports wrap, order preserved). Pinned by the
`board-ui` spec delta (`reorder-board-header`); regression-guarded by
`e2e/board.spec.ts::the header renders the controls in the pinned order (reorder-board-header)`.

## Verification legend

- **cargo** — Rust integration test (`cargo test <name>`), asserted against
  the real SQLite test database through the HTTP surface.
- **build** — `vp build` / `npm run types:check` / `vp check` (frontend
  compiles, types, lints clean).
- **G4** — the Phase G4 Playwright suite (click-throughs against the app AS
  SERVED — no mocked backend). The suite is WIRED: `playwright.config.ts`
  boots `e2e/webserver.sh`, which serves the pre-built `./target/debug/kanbyte`
  binary on a dedicated test port (8899) against a throwaway SQLite database
  (deleted + migrated on every boot; `serve` does not auto-migrate). Browsers
  are installed (chromium-1260). The nginx-front leg is DEFERRED to H1
  (docker is blocked on this host — adjudicated G4 scope note): every G4
  click-through runs against the binary-served app. Run with
  `npx playwright test` (one-time: `cargo build` + `npm run build`).

## Display elements → parity endpoints → verification

| # | Display element (board-ui spec) | Parity endpoint(s) | Verification |
| --- | --- | --- | --- |
| 1 | Board view: six stage columns in pipeline order (Brief, Spec, Tasks, Review, Test, Done — `overall.drawio`), empty columns rendered (R1 / F1) | `GET /api/board` (same assembly — the web handler renders the shared `board_json`) | **cargo**: `board_page::the_board_page_renders_the_six_stage_columns`, `api_board::the_board_groups_tickets_by_stage_in_pipeline_order`; **build**: `Board-B*.js` chunk; **G4**: `e2e/board.spec.ts::the board renders the six stage columns in pipeline order (row 1)` |
| 2 | Tag filter: agent-generated tags, exact-tag filtering (R1 / F1) | `GET /api/board?tag=` (the page's `/?tag=` runs the same `TicketService::board(tag)` filter; chips list the FULL unfiltered vocabulary) | **cargo**: `board_page::the_tag_filter_narrows_the_board_but_keeps_the_full_vocabulary`, `api_board::the_tag_filter_is_exact_and_agent_generated`; **G4**: `e2e/board.spec.ts::the tag filter narrows the board and keeps the full vocabulary (row 2)` |
| 3 | Card anatomy — 2-line truncated agent-generated title (R2 / F2) | `GET /api/tickets/{reference}` (board resource carries `title`) | **build** (line-clamp-2 on the title); **G4**: `e2e/board.spec.ts::card anatomy: title, tags, reference, summary, avatar (rows 3, 4, 7, 10)` |
| 4 | Card anatomy — tag meta line (R2 / F2; ticket-lifecycle R3) | board/ticket resource `tags` | **cargo**: `board_page::the_board_page_groups_tickets_and_carries_the_card_data`; **build**; **G4**: `e2e/board.spec.ts::card anatomy: title, tags, reference, summary, avatar (rows 3, 4, 7, 10)` |
| 5 | Card anatomy — reference/dependencies element (R2 / F2) | ticket resource `reference` (`KB-{n}`) + the application `DependencyResolver` (todo-level edges — the schema carries dependencies at the todo level; ticket-level reference/dependency columns do not exist) | **cargo**: `board_page::the_board_page_carries_the_todo_rows_keyed_by_ticket` (dependencies prop shape); **G4**: `e2e/board.spec.ts::card anatomy: dependency edges render on the card (row 5)` (seeded edges via `e2e/seed.mjs`) |
| 6 | Card anatomy — Review button on the footer control row (R2 element; R4 channel is F-2; fix-board-control-gaps supersedes the "Review link under summary" placement) | `POST /api/tickets/{reference}/review-prompt` (F-2) | **build**: the Review button renders inside the `data-slot="card-footer-controls"` row (the `review-link` slot is retired); **G4/F-2**: `e2e/controls.spec.ts::the Review button on the footer row prompts the owning Kanbyte agent (row 21)` |
| 7 | Card anatomy — truncated stage summary (R2 / F2) | ticket resource `description` (the agent-generated summary) | **build** (line-clamp); **G4**: `e2e/board.spec.ts::card anatomy: title, tags, reference, summary, avatar (rows 3, 4, 7, 10)` |
| 8 | History dropdown: event timeline + database reference at the bottom (F6; history-and-event-log R2) | `GET /api/tickets/{reference}/history` (fetched on open — read-only, no token ⇒ HumanUi ⇒ tickets:read) | **cargo**: `api_board::history_returns_the_timeline_and_the_database_reference`; **build**: `HistoryDropdown` compiles + lazy-fetch wiring; **G4**: `e2e/history-sse.spec.ts::the History dropdown shows the event timeline and the database reference (row 8)` |
| 9 | Artifact rows with assigned-agent icons (R2 / F2; artifacts-and-todos R3/R4) | `GET /api/todos` (the page groups the same resource by ticket reference); record-only rows greyed (R3) | **cargo**: `board_page::the_board_page_carries_the_todo_rows_keyed_by_ticket`, `api_todos::the_todo_list_carries_its_ticket_context`; **build** (status icons + greyed record-only rows); **G4**: `e2e/board.spec.ts::artifact rows render with assigned-agent icons; record-only rows greyed (rows 9, 25)` (todos seeded via `e2e/seed.mjs`) |
| 10 | Assigned avatar (R2 / F2) — **gap G4 fallback** | no avatar/identity read surface exists in the data model (documented below) — **CLOSED by add-agent-registry** (row 32): the card-level avatar now renders the assigned agent's registry icon; the unassigned/unknown fallback below is UNCHANGED | **build**: `AgentAvatar` initials fallback (deterministic from the agent name) + neutral placeholder glyph for the card-level avatar; **G4**: `e2e/board.spec.ts::card anatomy: title, tags, reference, summary, avatar (rows 3, 4, 7, 10)` — an UNASSIGNED card still renders the documented gap-G4 placeholder (the null-case rendering is identical); the assigned-icon leg is row 32 |
| 11 | Done card: database id shown, NO footer controls, NO Review control (R7 display half / F5; ticket-lifecycle R6; fix-board-control-gaps: the Review button IS a footer control, so R7 covers it) | ticket resource `db_id` (present on every ticket; the Done card shows it) | **cargo**: `board_page::the_done_column_carries_the_database_id_for_the_display`, `api_board::done_tickets_stay_fully_queryable`; **build**: Done cards render the `#db_id` row, no `card-footer-controls` slot, and no Review trigger anywhere; **F-2**: `e2e/done-and-stall.spec.ts::the Done card shows the database id and NO controls; it renders no Review control (rows 11, 26, 28)` |
| 12 | SSE live updates (F7; decision 4) | `GET /api/events/stream` (`update`-named frames, id = global seq, `Last-Event-ID` resume) | **cargo**: `api_events::the_event_stream_opens_as_a_long_lived_response`, `api_events::the_stream_builder_delivers_logged_events_as_sse_frames`; **build**: `useEventStream` hook (native reconnect + `</stream>` backoff reconnect); **G4**: `e2e/history-sse.spec.ts::SSE live updates refresh the board without a manual reload (row 12)` — against the binary-served app; the nginx-front leg (`proxy_buffering off`) is deferred to H1 |
| 13 | New Brief creation affordance (ticket-lifecycle R1: Web UI SHALL create the opening Brief) | `POST /api/tickets` (parity endpoint; no bearer token ⇒ HumanUi ⇒ tickets:write; API group is CSRF-exempt) | **cargo**: `api_tickets::the_ui_path_creates_lists_and_shows_tickets`; **build**: `NewBriefDialog` (title + description → fetch → reload); **G4**: `e2e/board.spec.ts::the New Brief dialog creates the opening Brief (row 13)` |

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
   fills them without reworking the component (fix-board-control-gaps later
   retired the `review-link` slot — the Review control moved INTO the footer
   control row). Done cards render NO footer
   slot at all (R7 display half). F-1 wires no card mutations — a control
   click does nothing yet (expected).

## F-2 handoff points

- `TicketCard` slots above (header controls, footer controls — the
  review-link slot is retired; fix-board-control-gaps moved the Review
  control into the footer row).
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
| 14 | Green Light (R5) — pending Brief cards; disappears once green-lit (then Create Spec appears) | `POST /api/tickets/{ref}/green-light` | renders only on `stage=brief && status=pending`; the swap to Create Spec comes from the server's status after reload (never a local toggle) | **cargo**: `api_pipeline::the_green_light_gate_records_the_event_and_is_idempotent`; **build**: `ActionButton` wiring; **G4**: `e2e/controls.spec.ts::green light appears on a pending Brief, disappears once green-lit, Create Spec is then offered (rows 14, 15)` |
| 15 | Create Spec (R3) — green-lit Brief cards | `POST /api/tickets/{ref}/create-spec` | renders only on `stage=brief && status=green-lit` (R5's eligibility rule — a pending Brief offers Green Light instead) | **cargo**: `api_pipeline::create_spec_is_gated_without_the_human_green_light`; **G4**: `e2e/controls.spec.ts::create spec closes the Brief and mints the Spec ticket (row 15)` |
| 16 | Create Tasks (R3) — non-closed Spec cards | `POST /api/tickets/{ref}/create-tasks` | renders on `stage=spec` while not closed/terminal (the endpoint is ungated) | **cargo**: `api_pipeline::the_chain_flows_from_brief_through_tasks_execution`; **G4**: `e2e/controls.spec.ts::create tasks and go drive the tasks stage from the board (rows 16, 17)` |
| 17 | Go (R3) — pending/in-progress Tasks/Review/Test cards (start/continue) | `POST /api/tickets/{ref}/go` | renders on executable stages while pending/in-progress; in-progress Go is the endpoint's idempotent no-op | **cargo**: `api_pipeline::the_chain_flows_from_brief_through_tasks_execution`; **G4**: `e2e/controls.spec.ts::create tasks and go drive the tasks stage from the board (rows 16, 17)` |
| 18 | Update (R3) — Tasks/Review/Test cards, typed prompt | `POST /api/tickets/{ref}/update-prompt` body `{message}` | `PromptDialog`; not terminal (the endpoint refuses only Done/inactive) | **cargo**: `api_update_prompt::the_update_prompt_channel_logs_the_message_on_the_owning_ticket`; **G4**: `e2e/controls.spec.ts::the Update control prompts the executing agent and logs the message (row 18)` |
| 19 | Brief action (R3; ticket-lifecycle R7) — Tasks/Review/Test cards, learnings prompt | `POST /api/tickets/{ref}/brief-restart` body `{learnings}` | `PromptDialog` (bodyKey `learnings`); not terminal | **cargo**: `api_pipeline::brief_restart_creates_a_new_brief_seeded_with_learnings`; **G4**: `e2e/controls.spec.ts::the Brief action restarts the chain from learnings (row 19)` |
| 20 | Red X delete (R3; ticket-lifecycle R4) — every non-terminal card | `DELETE /api/tickets/{ref}` | `DeleteControl` confirmation popup: **dismiss (Cancel/outside/Esc) ⇒ NO call, NO event**; confirm ⇒ soft delete + `ticket_soft_deleted` event | **cargo**: `api_tickets::confirmed_soft_delete_is_idempotent_and_restore_returns_active`; **G4**: `e2e/controls.spec.ts::delete confirmation DISMISSAL makes no call and emits no event (row 20)` + `e2e/controls.spec.ts::confirmed delete soft-deletes the ticket, logs the event, and leaves the board (row 20)` |
| 21 | Review button (R4) — on the footer control row (same row as the stage controls + the red X); every card that renders a footer (all non-Done cards); Done cards render NO Review control (R7 — fix-board-control-gaps supersedes the "link under the summary / every card incl. Done" reading) | `POST /api/tickets/{ref}/review-prompt` body `{message}` | `PromptDialog` (standard footer-button trigger); the endpoint's 409 refusal on Done stays as API defense (no Done control renders) | **cargo**: `api_tickets::the_review_prompt_channel_logs_the_message`; **G4**: `e2e/controls.spec.ts::the Review button on the footer row prompts the owning Kanbyte agent (row 21)`; the Done-card no-Review-control assertion is covered by `e2e/done-and-stall.spec.ts::the Done card shows the database id and NO controls; it renders no Review control (rows 11, 26, 28)` |
| 22 | Todo popup — pause (R6) — in-progress todo rows on non-terminal cards | `POST /api/todos/{todo_id}/pause` | pencil icon opens the popup (pause / send message / edit description — the edit leg is row 30); pause swaps the row icon via the reload (server status is the truth) | **cargo**: `api_todos::pause_requires_in_progress_and_resume_requires_paused`, `contract::the_todo_pause_pilot_ui_and_agent_paths_differ_only_in_actor`; **G4**: `e2e/todos.spec.ts::the todo popup pauses an in-progress todo and the pause icon resumes it (rows 22, 23)` + the dual-path pilot `e2e/contract.spec.ts::contract: the todo pause via both paths differs only in actor (api-parity R2)` |
| 23 | Todo popup — resume (R6) — the paused row's pause icon IS the resume control | `POST /api/todos/{todo_id}/resume` | "pressing it again SHALL resume" — one press posts resume; dependency-blocked resumes refuse (422, toasted) | **cargo**: `api_gating::pause_stays_available_while_blocked_but_resume_refuses`; **G4**: `e2e/todos.spec.ts::the todo popup pauses an in-progress todo and the pause icon resumes it (rows 22, 23)` + `e2e/todos.spec.ts::resuming a dependency-blocked todo is refused and the refusal toasts (rows 23, 28)` |
| 24 | Todo popup — send-message (R6) — typed prompt from the in-progress popup | `POST /api/todos/{todo_id}/message` body `{message}` | popup's second mode; delivered to the executing agent (fail-soft), logged `message_injected` | **cargo**: `api_todos::the_send_message_channel_logs_the_prompt`; **G4**: `e2e/todos.spec.ts::the todo popup sends a message to the executing agent (row 24)` |
| 25 | Record-only rows NOT actioned (R3) | n/a | record-only/future/complete rows render WITHOUT triggers (display-only, greyed per R3) | **build**: `TodoRow` trigger conditions; **G4**: `e2e/todos.spec.ts::record-only and future rows carry no triggers; complete rows stay display-only (row 25)` |
| 26 | Done card — no controls (R7) | n/a | Done cards render NO header controls, NO footer controls, NO todo triggers, and NO Review control (the Review button IS a footer control — R7 covers it; fix-board-control-gaps retires the "Review link stays" reading); db id shown; the read-only anatomy (artifact rows with their client-only chevrons) + History stay (Done stays fully queryable) | **cargo**: `api_pipeline::done_tickets_refuse_every_trigger`, `api_todos::todos_on_done_tickets_are_refused`; **build**: `TicketCard` suppression; **G4**: `e2e/done-and-stall.spec.ts::the Done card shows the database id and NO controls; it renders no Review control (rows 11, 26, 28)` |
| 27 | Stall badge (F9; agent-integration R6) — derived display state, NOT a control | no endpoint — additive board-page prop `stalledTickets` (read via the application supervisor service; `stall_detected` events ride the SSE reloads) | amber pill on cards whose agent run the sweep marked stalled; heartbeat recovery clears it on the next reload | **cargo**: `board_page::the_board_page_flags_tickets_with_stalled_runs_for_the_badge`; **G4**: `e2e/done-and-stall.spec.ts::the stall badge rides a seeded stalled run and a heartbeat clears it (row 27)` (the stalled run is seeded via `e2e/seed.mjs`; the heartbeat clears it through the real endpoint) |
| 28 | Error surfacing (all controls) | n/a | one toast channel (`lib/boardActions` → `ActionToasts`): the API's `message`/first validation error verbatim; network fallback text; dialogs stay open on failure | **build**: shared `performAction`; **G4**: `e2e/todos.spec.ts::resuming a dependency-blocked todo is refused and the refusal toasts (rows 23, 28)` (422 verbatim). The Done-card 409 refusal stays API-side defense (fix-board-control-gaps: Done cards render no Review control, so the 409-toast UI leg is retired; the refusal is guarded at the cargo level — `api_pipeline::done_tickets_refuse_every_trigger`, `api_todos::todos_on_done_tickets_are_refused`) |
| 29 | Settings page (add-settings-page; master-detail shell + AUTO-SAVE, redesign-settings-page; refine-settings-ux-and-prompt-variables §9/§10) — the board-header gear opens `/settings` as a shell: a vertical section nav (one item per registry group, registry order, data-driven) + one pane per section (heading = group label, helper line = the group's `description` when the registry carries one); EDITING IS AUTO-SAVE (§9 — the draft-then-save footer/bar is REMOVED): selects/toggles/the model picker fire ONE `PUT /api/settings/{key}` ON CHANGE; text inputs DEBOUNCE (~1s idle) into one PUT per field; the theme select rides the OPTIMISTIC path (§9.2 — the `.dark` class flips on change, reverted + toasted on failure); one `config_changed` event per changed key (the per-key audit is unchanged); every field reports its outcome through its per-field green/red indicator (§9.3 — the §10 lifecycle: GREEN fades out + auto-dismisses ~3s after landing; RED persists until the field's next save lands, carrying the API's message + keeping the value for correction); successful saves apply IN PLACE (no reload per change; the source badge flips client-side); per-row "Clear override" (DELETE) only while source=file; a settings-local filter narrows nav + panes by label/key/effective value; secrets listed valueless (D5); the Developer pane carries the config-cache Flush button (add-file-driven-config D3/D8 — `POST /api/settings/flush-cache`, the reload report renders inline); the theme override takes effect on the server-rendered head script (D3 — no client storage). No human-only path (decision 9) — the parity surface (endpoints/scopes/events) is unchanged | `GET /settings` (page); `GET /api/settings`; `PUT`/`DELETE /api/settings/{key}`; `POST /api/settings/flush-cache` | gear button (`data-testid="open-settings"`) → Inertia `Settings` page (shell: `settings-nav-{group}` buttons with `aria-current`, `settings-pane-{group}` panes, `settings-row-{key}` inputs/selects with the per-field indicator `settings-save-status-{key}` + the source badge, filter `settings-filter`, flush block `settings-flush-block`); the sticky Save bar is REMOVED — no `settings-save`/`settings-cancel` testids exist anywhere (their absence is pinned); saves apply IN PLACE (the row reflects its saved value; the source badge flips client-side); failures red the field + keep the value; "Clear override" (`settings-clear-{key}`) only while source=file; secret rows carry NO draft control | **cargo**: `settings::*`, `settings_store::*`, `settings_no_restart::*`, `api_settings::*`, `settings_page::*`, `contract::the_settings_pilot_...`; **G4**: `e2e/settings.spec.ts` (gear navigation + shell nav/panes, theme optimistic → file tier → server-rendered dark → clear, board toggle persistence, filter narrowing, partial-save failure → per-field indicator, keyboard operability, model-retry surfacing + refresh, save-feedback fade/persistence) + `e2e/design-system.spec.ts` (per-field feedback visibility in both themes + the token-conformance legs) |
| 30 | Todo popup — edit description (R6 family; fix-board-control-gaps) — in-progress todo rows on non-terminal cards | `PATCH /api/todos/{todo_id}` body `{description}` | the popup's third option ("Edit description…") opens a textarea prefilled with the current description; Save posts through the EXISTING endpoint (logs `todo_description_updated`; the artifact versions stay untouched — no new endpoint/scope/event); success reloads (server is truth), failures toast through the shared channel. Record-only/future/complete rows stay display-only; paused rows keep the one-press resume; record-only todos still ACCEPT the edit via the AGENT path (the parity row reads dual — the UI's scope is intentionally narrower) | **cargo**: `api_todo_creation::a_description_edit_logs_the_event_and_touches_no_artifact_version`, `api_todo_creation::record_only_todos_accept_description_edits`, `api_todo_creation::an_unknown_todo_description_update_refuses_with_422`, `api_todo_creation::the_ui_and_agent_paths_differ_only_in_actor_on_todo_creation` (the dual-path leg); **G4**: `e2e/todos.spec.ts::the todo popup edits an in-progress todo's description (row 30)` |
| 31 | Assign control (add-agent-registry; board-ui) — the footer control row's agent dropdown (the ENABLED registry agents + "unassigned") on every non-terminal card; Done cards render NO Assign control | `POST /api/tickets/{ref}/assign-agent` body `{agent}` (`""`/absent unassigns) | the dropdown lists the registry's enabled entries (the board payload's `agents` prop — one fetch; disabled entries never appear); choosing an agent posts through the parity endpoint + reloads (the control reflects the server's `assigned_agent` — never a local toggle); "unassigned" clears; failures toast through the shared channel. Idempotent (an unchanged assignment logs no second event); 409 Done stays API-side defense (no Done control renders) | **cargo**: `api_agents::the_assign_agent_endpoint_sets_and_clears_the_assignment`, `api_agents::assign_agent_is_idempotent_without_a_second_event`, `api_agents::assign_agent_refuses_unknown_ticket_unknown_agent_and_done`; **G4**: `e2e/agent-registry.spec.ts` (assign from the board → the control reflects it → History shows the `agent_assigned` event; unassign clears) |
| 32 | Card avatar — the assigned agent's registry icon (add-agent-registry; **gap G4 closure**; R2/F2 family) | derived display state — NO dedicated endpoint: the ticket resource carries `assigned_agent`; the board payload's `agents` prop (registry map) supplies the icon by name | the card-level avatar renders the assigned registry agent's icon (glyph key or image URL); unknown/missing names keep the documented initials fallback; an UNASSIGNED card renders the neutral placeholder (row 10's null-case rendering — unchanged); todo rows keep resolving their own `assigned_agent` names the same way | **cargo**: `api_agents::the_registry_endpoint_lists_every_entry` (the registry map); **build**: `AgentAvatar` icon resolution; **G4**: `e2e/agent-registry.spec.ts` (the avatar renders the assigned icon) + `e2e/board.spec.ts::card anatomy: … avatar` (the unassigned placeholder is unchanged) |
| 33 | Settings — Agents group (add-agent-registry) — registry rows + inline add/edit/disable (thin-client pattern: reload after writes); the `agent.default_assigned` key picks the default assigned agent | `GET`/`POST /api/agents` + `PATCH`/`DELETE /api/agents/{name}`; the default via `PUT`/`DELETE /api/settings/{key}` with key `agent.default_assigned` | the Agents group lists every registry entry (disabled included) with inline add/edit/disable; writes reload (server is truth); the default-assigned choice key validates against the ENABLED pool on save (a non-pool name refuses 422 — the reason names the pool); every mutation audits `agent_registry_changed` (ticketless) with the request's channel | **cargo**: `api_agents::*` (the registry endpoints), `api_settings::*` / `settings::*` (the `agent.default_assigned` key + pool validation); **G4**: `e2e/agent-registry.spec.ts` (the Agents group add/edit legs) |
| 34 | Launch menu — Reconnect (add-session-recovery; board-ui) — the rocket on actionable cards' footer control row opens the session-management menu: the ticket's runs (owning first) with status/session name/tab presence; per-run Reconnect restores the binding of a still-available session (herdr tab reopens + attaches; no new session, no prompt) | `POST /api/tickets/{ref}/reconnect-session` body `{run_id?}` (absent ⇒ the owning run) | the menu lists the runs from the board payload's `runs` prop (single fetch — no N+1); Reconnect posts + reloads (server is truth); already-bound runs are idempotent (no duplicate tab/event); a refused reconnect (409 unavailable/sessionless) toasts the API's reason and the run's row offers Start-new-session; failures toast through the shared channel. Availability is probed SERVER-SIDE at action time (the payload carries the session-on-record signal, not a live probe) | **cargo**: `api_session_recovery::reconnect_rebinds_an_available_session_and_logs_the_event`, `api_session_recovery::reconnect_is_an_idempotent_no_op_when_the_run_is_already_bound`, `api_session_recovery::reconnect_refuses_unavailable_and_sessionless_runs_with_409`, `contract::the_reconnect_session_pilot_ui_and_agent_paths_differ_only_in_actor`; **G4**: `e2e/session-recovery.spec.ts` (menu lists runs; reconnect a tab-closed session → tab restored + History event; refused → offer restart) |
| 35 | Launch menu — Start-new-session + model choice (add-session-recovery; board-ui) — the menu's per-run restart: a fresh session re-paired as a NEW run record carrying the ticket history + herdr tab; the old run record stays; the restarted run REUSES the session name (D8) | `POST /api/tickets/{ref}/restart-session` body `{run_id?, model?}` — absent model ⇒ the pin chain (assigned agent → default assigned → global → server default) | the model choice lists the pin chain's sources (the registry's pins + the global default); choosing a model posts it (422 on a malformed shape — the registry's `providerID/modelID` rule); success reloads — the menu reflects the NEW run (server is truth); the `session_recovered` event shows in History; two herdr tabs can carry the same LABEL after a restart with the old tab open (labels aren't keys; the FNV-1a suffix keeps agent NAMES unique — expected, no action) | **cargo**: `api_session_recovery::restart_re_pairs_a_fresh_session_as_a_new_run_carrying_the_history`, `api_session_recovery::restart_records_the_chosen_model_and_refuses_malformed_ones_with_422`, `api_session_recovery::restart_without_a_model_resolves_the_pin_chain`, `contract::the_restart_session_pilot_ui_and_agent_paths_differ_only_in_actor`; **G4**: `e2e/session-recovery.spec.ts` (restart with a model choice → new run + tab + event) |
| 36 | Launch menu — Done suppression + read-only endpoint (add-session-recovery D6/D7) — Done cards render NO launch control (R7 footer prohibition); the menu displays the single global OpenCode endpoint READ-ONLY (per-session endpoint choice = multi-node routing — a different architecture; flagged in the change's report) | n/a (display state) | no launch control on Done cards' footer (the endpoint's 409 refusal on Done stays API-side defense); the menu's endpoint row shows the resolved `opencode_api_url` (the board page's prop — read-only, no control); keyboard-operable: real buttons + labels, Escape/outside-click close | **cargo**: `api_session_recovery::done_tickets_refuse_both_recovery_endpoints_with_409`, `board_page::the_board_page_carries_the_run_summaries_for_the_launch_menu`; **build**: `TicketCard` suppression (the Done branch renders no footer at all) + `LaunchControl` endpoint row; **G4**: `e2e/session-recovery.spec.ts` (the Done card renders no launch control) |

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
   truth. **Superseded by fix-board-control-gaps**: the Review control IS a
   footer-row button now, so R7's prohibition covers it — Done cards render
   NO Review control (the endpoint's 409 refusal stays as API defense). The
   "Review link stays on Done" reading above is retired.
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

---

# Phase G4 — the Playwright suite (task 7.4 + task 5.4's UI-path leg)

The click-throughs above marked **G4** now run as a real suite
(`npx playwright test`) against the app AS SERVED — no mocked backend
(platform-and-testing R4): the real binary, real SQLite, real services,
real endpoints. Every row of both tables above is verified by at least one
e2e spec (the verification column cites `e2e/<file>::<test>`).

## How to run it

```sh
cargo build        # one-time: the app binary (e2e prefers it over cargo run)
npm run build      # one-time: the frontend assets (public/build manifest)
npx playwright test
```

- The binary/assets are built ONCE by hand: `e2e/webserver.sh` PREFERS the
  pre-built `./target/debug/kanbyte` over `cargo run` (a parallel build may
  hold the cargo target lock; the suite must never block on it) and fails
  fast with the build instruction when the binary or the asset manifest is
  missing.
- `playwright.config.ts` wires `webServer: bash e2e/webserver.sh` on a
  dedicated test port (`E2E_PORT`, default 8899 — away from the dev 8000 and
  the container 8080), `URL /up` health gate, `reuseExistingServer` off in
  CI. Port/base URL/DB file are all config/env — no hardcoded host paths.

## webServer design (throwaway database)

`e2e/webserver.sh` deletes the throwaway DB (`E2E_DB_FILE`, default
`storage/app/e2e.sqlite`, WAL sidecars included), runs `migrate --force`
(`serve` does NOT auto-migrate), then `exec serve --port $E2E_PORT` with
`DATABASE_URL`/`APP_URL` from the process environment (env wins over `.env`;
`APP_URL` must match the incoming `Host` header or the framework 400s).
Every boot therefore starts from a clean, fully-migrated schema.

**nginx-front leg: DEFERRED to H1.** Docker is down on this host (adjudicated
G4 scope note), so the suite runs against the binary-served app. The
binary-served leg exercises the same stream + controls; the nginx leg adds
only the `proxy_buffering off` SSE tuning (row 12's note) and is re-run there
in H1. "No mocked backend" holds on either leg.

## Seeding approach (fixture tooling, not mocks)

Todos are agent-minted — there is NO create-todo API path — so the todo-popup
click-throughs, the dependency-edge fixture, the Done-card fixture, and the
stall badge seed their rows through `e2e/seed.mjs` (Node's built-in
`node:sqlite` — no new dependency), invoked synchronously from the spec
helpers. The seeder mirrors the repository's own id-minting exactly
(`todo-{max(id)+1}` — never collides with repository-minted ids) and its
INSERTs match the migration schemas. This is the same repository-level
seeding pattern `tests/contract.rs` uses for its pre-state fixtures; the app
under test is untouched. Ticket fixtures go through the REAL parity
endpoints (`POST /api/tickets`, green-light, create-spec, …) — never seeded.

## Determinism + selector strategy

- ONE worker, no fully-parallel (shared DB, global reference minting, SSE
  reload debounce), `retries: 0` — assertion failures are never retried
  away; infra flakes re-run the suite (plan §3).
- Fixtures are unique per test (`randomUUID`-style suffixed titles/tags);
  side-A fixtures are discovered by title via `GET /api/tickets`.
- Selectors: `data-testid` where the plan allows test-only ids
  (`card-{ref}`, `stall-badge-{ref}`, `todo-row-{id}`, `action-toasts`,
  `history-panel`), otherwise roles + accessible names (buttons/links/
  headings), `aria-label`s (columns, tag filter, todo controls), and
  placeholders (dialogs). No CSS-structure selectors beyond the column
  containers (`main > section`, which ARE the stable column contract).
- Waits: Playwright auto-waiting + explicit `expect` polls; the SSE-triggered
  debounced reloads are absorbed by locator re-resolution. No sleeps.

## Specs → checklist rows

| Spec | Covers |
| --- | --- |
| `e2e/board.spec.ts` | rows 1, 2, 3, 4, 5, 7, 9, 10, 13, 25 (display layer + New Brief) |
| `e2e/controls.spec.ts` | rows 14–21 (stage controls, prompts, delete, Review button) |
| `e2e/todos.spec.ts` | rows 22–25, 28, 30 (todo popup, display-only rows, blocked-resume toast, description edit + the artifact-row chevron expand/collapse) |
| `e2e/history-sse.spec.ts` | rows 8, 12 (history timeline, SSE live update) |
| `e2e/done-and-stall.spec.ts` | rows 11, 26, 27 (Done card — no Review control; stall badge + heartbeat) |
| `e2e/contract.spec.ts` | the dual-path contract pilots (task 5.4's UI-path leg; api-parity R2 — see `parity-matrix.md` "Contract harness") |
| `e2e/settings.spec.ts` | row 29 (settings page: gear navigation, shell section nav + panes, theme draft → file tier → server-rendered head script, board-toggle persistence, filter narrowing, partial-save failure, keyboard operability) |
| `e2e/agent-registry.spec.ts` | rows 31, 32, 33 (add-agent-registry: the board Assign control → parity endpoint → History event; the card avatar renders the assigned icon; the settings Agents group add/edit + the `agent.default_assigned` choice) |
| `e2e/session-recovery.spec.ts` | rows 34, 35, 36 (add-session-recovery: the launch menu lists runs with state; reconnect a tab-closed session → tab restored + History event; restart with a model choice → new run + tab + event; refused reconnect → offer restart; the Done card renders no launch control) |

## Contract driver (task 5.4 completion)

`e2e/helpers/parity.ts` reimplements the pinned normalization rules 1–4 of
`docs/parity-matrix.md` ("Contract harness") — the Rust module
`tests/contract/parity.rs` is the reference implementation and cannot be
imported by the Playwright leg. `e2e/contract.spec.ts` runs the two api-parity
R2 pilots (stage trigger; todo pause + resume) with side A driving the
BROWSER and side B driving the same endpoints with a scoped token; identical
frames + normalized snapshots are asserted with the per-side actor checked
separately (`human-UI` vs `KanByte agent`). One documented widening: the
ordinal guard is 9999 here (the suite accumulates references across the whole
run on one shared database) vs the Rust module's 40 — the descending-
replacement semantics are identical.

The settings dual-path pilot (add-settings-page task 7.1) lives on the CARGO
side (`tests/contract.rs::the_settings_pilot_...`) because settings events are
ticketless — there is no per-ticket history to chain. Its UI-leg counterpart
is `e2e/settings.spec.ts`, which asserts the same parity contract against the
resulting STATE (the settings page writes through the identical endpoints;
the event-shape parity is pinned by the cargo pilot).
