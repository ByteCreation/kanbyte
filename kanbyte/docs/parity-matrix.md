# Parity matrix

The published mapping of every board-UI control to its parity endpoint
(build-plan E2; task 5.2; api-parity R1): **control → endpoint → pre-state →
state delta → events emitted → actor → contract-test id**. One state, two
doors: every UI capability is ONE endpoint in `src/routes/api.rs`, and every
endpoint is either a UI control's parity endpoint or a documented
agent-API-only capability (design decision 9 — there is no privileged
human-only path).

**Kept truthful by a test.** `tests/parity_matrix_coverage.rs` (the E-gate
coverage check) parses `src/routes/api.rs` and this document and fails when:
a route is missing from the matrix, the matrix documents a phantom endpoint,
a board-ui control family (R1–R7 + F9) is unmapped, an endpoint lacks its
reverse-coverage trigger, or the documented route tally drifts. Update this
matrix in the same change as every API change — together with
[`AGENT_API.md`](AGENT_API.md) (api-parity R3).

## Conventions

- **Endpoints** are written as `` `METHOD /api/path` `` with the route file's
  exact placeholders (`{reference}`, `{todo_id}`, `{stage}`, `{id}`). Scopes
  are the `require_scope` vocabulary from `src/application/tokens.rs`.
- **Actor** is the channel recorded on the events an action emits — the
  request's actor channel, resolved by the scoped-token middleware: no bearer
  token ⇒ `human-UI` (the Web UI path, gap G5); a valid scoped token ⇒ its
  declared channel (`Overseer-Agent` / `KanByte agent`; no declaration ⇒
  `KanByte agent`); the seeded `KANBYTE_SEED_TOKEN` ⇒ `Overseer-Agent`;
  system auto-advance ⇒ `auto`. The actor is the ONLY field that differs
  between the two paths (api-parity R2).
- **Events** are listed as their stored kind strings (the canonical wire
  forms; see `src/infra/sqlite/mapping.rs` and the event-category table in
  `AGENT_API.md`).
- **Contract-test ids** are `test_file::test_name` (runnable as
  `cargo test <test_name>`); `contract::…` are the Phase E-2 dual-path
  pilots. `e2e/…` ids are the Phase G4 Playwright UI-path legs (runnable as
  `npx playwright test <file>`); they share the pinned contract below.

## Forward matrix — every board-ui control

| Control | Endpoint | Pre-state | State delta | Events emitted | Actor | Contract-test id |
| --- | --- | --- | --- | --- | --- | --- |
| Board view + tag filter (board-ui R1 / F1) | `GET /api/board` (optional `?tag=` exact-tag filter) | any | none (read-only; inactive tickets never appear) | none | n/a (read) | `api_board::the_board_groups_tickets_by_stage_in_pipeline_order`, `api_board::the_tag_filter_is_exact_and_agent_generated`, `api_board::inactive_tickets_never_appear_on_the_board` |
| Card anatomy (board-ui R2 / F2) | `GET /api/tickets/{reference}` + `GET /api/todos` + `GET /api/tickets/{reference}/artifact` + `GET /api/tickets/{reference}/artifact/versions` | ticket exists (404 otherwise) | none (read-only) | none | n/a (read) | `api_tickets::the_ui_path_creates_lists_and_shows_tickets`, `api_todos::the_todo_list_carries_its_ticket_context`, `api_artifacts::the_artifact_endpoint_reads_the_current_version_and_the_append_only_log` |
| History dropdown (board-ui R2 element / F6) | `GET /api/tickets/{reference}/history` | ticket exists (404 otherwise) | none (read-only; Done tickets stay queryable) | none (renders the timeline + database reference) | n/a (read) | `api_board::history_returns_the_timeline_and_the_database_reference`, `api_board::done_tickets_stay_fully_queryable` |
| Green Light (board-ui R5 / F3) | `POST /api/tickets/{reference}/green-light` (tickets:write) | Pending Brief, active (409 on Done; 422 non-Brief/inactive) | status `pending` → `green-lit`; card becomes eligible for Create Spec; the control disappears once green-lit | `human_green_light` — idempotent (a retry never duplicates the gate event) | request channel (UI ⇒ `human-UI`) | `api_pipeline::the_green_light_gate_records_the_event_and_is_idempotent` |
| Create Spec (board-ui R3 / F3) | `POST /api/tickets/{reference}/create-spec` (pipeline:trigger) | green-lit Brief (without the gate: refused 422 + `stage_action_refused` event; 409 Done) | the ticket advances Brief → Spec **in place**, landing `pending` (no successor ticket, no close) | `stage_triggered` (spec) only; gated attempt: `stage_action_refused` | request channel | `api_pipeline::create_spec_is_gated_without_the_human_green_light`, `contract::the_stage_trigger_pilot_ui_and_agent_paths_differ_only_in_actor`, `e2e/contract.spec.ts::contract: the stage trigger via both paths differs only in actor (api-parity R2)` |
| Create Tasks (board-ui R3 / F3) | `POST /api/tickets/{reference}/create-tasks` (pipeline:trigger) | Spec-stage ticket, active (ungated; 409 Done; 422 non-Spec) | the ticket advances Spec → Tasks **in place**, landing `pending` | `stage_triggered` (tasks) only | request channel | `api_pipeline::the_ticket_advances_from_brief_through_tasks_execution` |
| Go (board-ui R3 / F3) | `POST /api/tickets/{reference}/go` (pipeline:trigger) | Pending Tasks/Review/Test ticket (422 non-executable stage; 409 non-Pending) | ticket `pending` → `in-progress` while the stage's execution runs | `stage_triggered` (the stage) — idempotent while `in-progress` | request channel | `api_pipeline::the_ticket_advances_from_brief_through_tasks_execution` |
| Update (board-ui R3 / F3) | `POST /api/tickets/{reference}/update-prompt` (tickets:write), body `{"message": …}` | actionable ticket (409 Done; 422 inactive / empty message) | none (event-only + best-effort live delivery to the owning agent — fail-soft) | `message_injected` ("update prompt to the executing agent: …" — the update-specific detail; a dedicated endpoint instead of a review-prompt reuse so the logged detail is not misleading) | request channel | `api_update_prompt::the_update_prompt_channel_logs_the_message_on_the_owning_ticket`, `contract::the_update_prompt_pilot_ui_and_agent_paths_differ_only_in_actor` |
| Brief action (board-ui R3 / F3; ticket-lifecycle R7) | `POST /api/tickets/{reference}/brief-restart` (pipeline:trigger), body `{"learnings": …}` | any non-Done ticket (409 Done; 422 missing learnings) | the ticket **resets to Brief in place** (status `pending`); history preserved (events + versioned artifacts); a fresh Brief artifact version seeded with the learnings is appended; no new ticket | `stage_triggered` (brief) only | request channel | `api_pipeline::brief_restart_resets_the_ticket_to_brief_seeded_with_learnings` |
| Red X delete with confirmation (board-ui R3 / F3; ticket-lifecycle R4) | `DELETE /api/tickets/{reference}` (tickets:write) — the endpoint takes the CONFIRMED action; dismissing the popup never calls it (no call, no event). Agent counterpart: `POST /api/tickets/{reference}/restore` | active, non-Done ticket (409 Done; idempotent on `inactive`) | status → `inactive` (soft delete, never hard); restore returns the ticket to active (409 unless `inactive`) | `ticket_soft_deleted` / `ticket_restored` | request channel | `api_tickets::confirmed_soft_delete_is_idempotent_and_restore_returns_active` |
| Review button (board-ui R4 / F8) — on the footer control row (same row as the stage controls + the red X; fix-board-control-gaps supersedes the "link under the summary" placement); Done cards render NO Review control (R7) | `POST /api/tickets/{reference}/review-prompt` (tickets:write), body `{"message": …}` | actionable ticket (409 Done — the API's defense, no Done control renders; 422 inactive) | none (event-only + best-effort live delivery to the owning Kanbyte agent's session — fail-soft) | `message_injected` ("review prompt to the owning Kanbyte agent: …") | request channel | `api_tickets::the_review_prompt_channel_logs_the_message` |
| Todo popup — pause (board-ui R6 / F4) | `POST /api/todos/{todo_id}/pause` (todos:write) | in-progress todo on an actionable ticket (422 other statuses / record-only; 409 Done ticket) | todo status → `paused` (the row icon swaps to the pause icon) | `paused` | request channel | `api_todos::pause_requires_in_progress_and_resume_requires_paused`, `contract::the_todo_pause_pilot_ui_and_agent_paths_differ_only_in_actor`, `e2e/contract.spec.ts::contract: the todo pause via both paths differs only in actor (api-parity R2)` |
| Todo popup — resume (board-ui R6 / F4) | `POST /api/todos/{todo_id}/resume` (todos:write) | paused todo (422 other statuses; 422 while dependency-blocked; 409 Done ticket) | todo status → `in-progress` (the second press of the pause icon) | `resumed` | request channel | `api_todos::pause_requires_in_progress_and_resume_requires_paused`, `api_gating::pause_stays_available_while_blocked_but_resume_refuses` |
| Todo popup — send-message (board-ui R6 / F4) | `POST /api/todos/{todo_id}/message` (todos:write), body `{"message": …}` | actionable (non-record-only) todo (422 record-only; 409 Done ticket) | none (event-only + best-effort live delivery to the executing agent — fail-soft) | `message_injected` ("message for the executing agent of todo …") | request channel | `api_todos::the_send_message_channel_logs_the_prompt` |
| SSE live updates (F7 / decision 4; pushes the History timeline and the F9 stall badge) | `GET /api/events/stream` (tickets:read) — one `update`-named frame per event-log row (id = the global seq); `Last-Event-ID` resume replays after the cursor | any (long-lived connection) | none (push) | none (pushes event rows) | n/a (read) | `api_events::the_event_stream_opens_as_a_long_lived_response`, `api_events::the_stream_builder_delivers_logged_events_as_sse_frames` |
| Stall badge (F9 / G6) | derived display state — NO dedicated endpoint: `stall_detected` events surface through `GET /api/tickets/{reference}/history` and `GET /api/events/stream`; the run's liveness is kept by the agent-side `POST /api/agent-runs/{id}/heartbeat` (runs:write) | an active run silent beyond `HEARTBEAT_TIMEOUT_SECONDS` | the supervisor sweep marks the run `stalled` (surfaced on the card); a heartbeat from a stalled run resumes it | `stall_detected` (+ `stall_recovery_attempted` on recovery; heartbeat resolution logged by the supervisor) | sweep/recovery channel (agent heartbeat ⇒ its channel) | `api_agent_runs::a_stalled_run_resumes_and_logs_the_resolution`, `agent_supervisor` sweep/recovery tests |
| Done card — no controls (board-ui R7 / F5) | no controls — the ticket resource (`GET /api/tickets/{reference}`, board) carries `db_id` for the database reference shown on the card | Done ticket (terminal) | none | none — every mutation on a Done ticket is refused 409 (see the guard rows above) | n/a | `api_pipeline::done_tickets_refuse_every_trigger`, `api_todos::todos_on_done_tickets_are_refused`, `api_pipeline_outcomes::done_tickets_refuse_the_outcome_endpoints` |
| Settings affordance + settings page (board-ui add-settings-page; master-detail shell + draft-then-save — redesign-settings-page: section nav from the registry groups, pane drafts saved one PUT per changed field) | `GET /api/settings` (settings:read) + `PUT /api/settings/{key}` + `DELETE /api/settings/{key}` (settings:write) | any (404 unknown/secret key; 422 invalid value; 403 insufficient scope — no state change) | kanbyte.env file entry written / removed; resolution kanbyte.env → built-in default (add-file-driven-config D4) | `config_changed` (ticketless; `{key, old_value, new_value, old_source, new_source}`; D9) | request channel (UI ⇒ `human-UI`; scoped token ⇒ its channel) | `api_settings::the_settings_endpoint_lists_every_registry_item_resolved`, `api_settings::a_put_writes_the_file_entry_and_audits_it`, `api_settings::a_delete_clears_the_file_entry_and_restores_the_default_tier`, `contract::the_settings_pilot_ui_and_agent_paths_differ_only_in_actor`, `e2e/settings.spec.ts::settings: the UI and API paths differ only in actor (api-parity R2)` |
| Theme toggle (board header; add-theme-toggle, migrated to the settings store by add-settings-page D3) | `PUT /api/settings/{key}` + `DELETE /api/settings/{key}` with key `theme` (settings:write) — no dedicated endpoint; the toggle writes the `theme` setting | any (422 values other than light/dark) | theme entry set / cleared; unset = follow the OS `prefers-color-scheme`; the head script renders the server-side value pre-paint | `config_changed` | request channel | `api_settings::a_put_writes_the_file_entry_and_audits_it`, `contract::the_settings_pilot_ui_and_agent_paths_differ_only_in_actor`, `e2e/settings.spec.ts::settings: the UI and API paths differ only in actor (api-parity R2)` |
| Assign control (board-ui; add-agent-registry) — the footer control row's agent dropdown (the enabled registry agents + "unassigned"); Done cards render NO Assign control | `POST /api/tickets/{reference}/assign-agent` (tickets:write), body `{"agent": <name> \| ""}` — an empty/absent agent unassigns | non-Done ticket (409 Done; 404 unknown ticket / unknown agent name) | `tickets.assigned_agent` set / cleared (no FK — a removed name degrades to the documented fallback, D3); idempotent (an unchanged assignment stands as-is, no second event) | `agent_assigned` — `{agent, previous}` (nulls when unset/unassigned) | request channel (UI ⇒ `human-UI`) | `api_agents::the_assign_agent_endpoint_sets_and_clears_the_assignment`, `api_agents::assign_agent_is_idempotent_without_a_second_event`, `api_agents::assign_agent_refuses_unknown_ticket_unknown_agent_and_done` |
| Launch menu — Reconnect (board-ui; add-session-recovery) — the rocket on actionable cards' footer control row (Done cards render none, R7) opens the session-management menu: the ticket's runs (owning first) with status/session name/tab presence; per-run Reconnect | `POST /api/tickets/{reference}/reconnect-session` (tickets:write), body `{"run_id": <id> \| absent}` — absent defaults to the ticket's OWNING run | actionable ticket with a run carrying an AVAILABLE session (409 Done; 422 inactive; 404 unknown ticket/run or a foreign run; 409 sessionless run / UNAVAILABLE session — the menu then offers restart) | the run's herdr tab (re)opens in the ticket's workspace + attaches to the run; NO new session, NO prompt; idempotent on an already-bound run (no duplicate tab, no duplicate event) | `session_recovered` — `{action: "reconnected", run_id, session_id}` | request channel (UI ⇒ `human-UI`) | `api_session_recovery::reconnect_rebinds_an_available_session_and_logs_the_event`, `contract::the_reconnect_session_pilot_ui_and_agent_paths_differ_only_in_actor`, `e2e/session-recovery.spec.ts` |
| Launch menu — Start-new-session (board-ui; add-session-recovery) — the menu's per-run restart + the model choice (the registry's pins + the global default — the pin chain's sources); the endpoint displays READ-ONLY (D7 — single global `opencode_api_url`; no per-session endpoint choice) | `POST /api/tickets/{reference}/restart-session` (tickets:write), body `{"run_id": <id> \| absent, "model": <providerID/modelID> \| absent}` — absent model ⇒ the pin chain (assigned agent → default assigned → global → server default) | actionable ticket with a run (409 Done; 422 inactive / malformed model; 404 unknown ticket/run or a foreign run) | a fresh session re-paired as a NEW run record carrying the ticket history (the supervisor's regeneration pattern) + its herdr tab (fail-soft); the old run record STAYS; the restarted run REUSES the session name (D8) | `session_recovered` — `{action: "restarted", run_id, session_id, model?}` | request channel | `api_session_recovery::restart_re_pairs_a_fresh_session_as_a_new_run_carrying_the_history`, `contract::the_restart_session_pilot_ui_and_agent_paths_differ_only_in_actor`, `e2e/session-recovery.spec.ts` |
| Card avatar (gap G4 closure; board-ui) — the card-level assigned avatar renders the assigned agent's registry icon | derived display state — NO dedicated endpoint: the ticket resource (`GET /api/tickets/{reference}`, board) carries `assigned_agent`; the registry map (`GET /api/agents`) supplies the icon by name | any | none (read-only rendering; unknown/missing names keep the documented initials fallback) | none | n/a (read) | `api_agents::the_registry_endpoint_lists_every_entry` |
| Settings — Agents group (add-agent-registry) — registry rows + inline add/edit/disable (thin-client pattern: reload after writes); the `agent.default_assigned` key picks the default assigned agent (validated against the ENABLED pool on save — a non-pool name refuses 422) | `GET /api/agents` (agents:read) + `POST /api/agents` (agents:write) + `PATCH /api/agents/{name}` (agents:write) + `DELETE /api/agents/{name}` (agents:write); the default via `PUT` / `DELETE /api/settings/{key}` with key `agent.default_assigned` (settings:write) | any (404 unknown agent; 422 duplicate name / invalid field shape / non-pool default; 403 insufficient scope — no state change) | the registry row created / merged / removed; the settings override upserted / cleared | `agent_registry_changed` (ticketless; `{action, name, fields}` — the changed fields only on update; D2) + `config_changed` for the settings key | request channel (UI ⇒ `human-UI`; scoped token ⇒ its channel) | `api_agents::a_post_registers_an_agent_and_audits_it`, `api_agents::a_patch_merges_and_audits_the_changed_fields`, `api_agents::a_delete_removes_and_audits_and_an_unknown_404s_without_an_event`, `api_agents::invalid_fields_refuse_with_422` |
| Settings — model picker (add-file-driven-config D8) — the `opencode_model` row's discovered-models picker, shared with the first-start wizard's step 2 | `GET /api/models` (settings:read), optional `?directory=…&api_url=…` (the wizard passes the ENTERED values — not yet saved; the Settings picker omits them and reads the resolved settings) | any (403 insufficient scope) | none (read-only proxy of the OpenCode model listing + default; no caching) | none | n/a (read) | `api_models::the_models_endpoint_reads_the_pinned_envelope`, `api_models::the_models_endpoint_degrades_gracefully_when_unreachable`, `api_models::the_models_endpoint_warns_on_an_empty_listing_for_the_entered_dir` |
| Settings — flush config cache (add-file-driven-config D3/D8) — the Developer group's flush-config-cache button: a hand-edited kanbyte.env reaches the running app only through the flush (the cache is read-once; there is no file watcher) | `POST /api/settings/flush-cache` (settings:write) | any (403 insufficient scope) | kanbyte.env re-read into the config cache; `{reloaded, warnings}` — never a hard failure (a missing file reports `reloaded: false` + a warning) | none (a cache refresh, not a settings change — no audit) | n/a (no event) | `api_settings::the_flush_cache_endpoint_rereads_a_hand_edited_kanbyte_env`, `api_settings::the_flush_cache_endpoint_reports_a_missing_file_gracefully` |
| Settings — directory picker (enforce-config-dependencies Batch F) — the folder-icon button beside the project_dir inputs (the guidance dialog + the Project section row — BOTH inputs, universal scope) opens the platform's NATIVE OS directory dialog server-side (browser-first is NOT POSSIBLE — design.md §Batch F records the verdict; LINUX: zenity→kdialog→yad ladder, MACOS: osascript choose-folder, WINDOWS: PowerShell FolderBrowserDialog) and returns the chosen ABSOLUTE path (POPULATE, NOT auto-save — the owner still presses Save); a UI affordance, NOT agent-facing (the dialog appears on the SERVER HOST's display — the local-browsing premise, decision 22; AGENT_API.md gains nothing — recorded reasoning) | `POST /api/settings/pick-folder` (settings:write — the settings-adjacent affordance, the flush-cache precedent) | any (403 insufficient scope — no state change); the outcome ladder is graceful, never a 5xx: cancel → `cancelled` (no error — deliberate), tool missing / dialog fails → `unavailable` (the manual input stays fully available — the picker is a convenience, never the only door), the server-side bound expires → `timed_out` | none (the picker returns a STRING; the save that follows rides `PUT /api/settings/{key}` + the existing validation) | none (a picker result is not a config change — no audit; the save that follows rides `config_changed`) | request channel (UI ⇒ `human-UI`; scoped token ⇒ its channel) — a UI affordance; an agent caller gets nothing usable (the dialog appears on the server host's display) | the hermetic fake-binary unit tests in `src/infra/picker.rs` (success / cancel / missing tool / dialog failure / timeout + the per-OS ladder dispatch shape), `api_picker::the_picker_endpoint_degrades_gracefully_without_a_display` (headless-guarded), `api_picker::the_picker_endpoint_refuses_an_insufficient_scope_before_any_dialog` |
| Settings — Prompts section (add-stage-prompt-files; the per-stage model selector landed with refine-settings-prompts-and-stage-models) — dedicated pane (NOT a registry group — prompts are files, not kanbyte.env keys, so they carry no `SettingKey`); nav item BEFORE Developer (the Developer-last invariant); six stages in flow order, each with its source badge (`project`/`default`), a markdown editor, a per-stage MODEL selector (the discovered models + a "Use default" fall-through option — reusing the page-level `GET /api/models` discovery), Save, and Restore default; helper text names `<project_dir>/kanbyte/prompts/` + the version-control story | `GET /api/prompts` + `GET /api/prompts/{stage}` (prompts:read) + `PUT /api/prompts/{stage}` + `POST /api/prompts/{stage}/restore-default` (prompts:write) — the parity endpoints, no human-only path; the wire shape carries the model (`content` + `model`, null when unset; the pick writes `providerID/modelID`, empty = unset) | `project_dir` set (writes 422 otherwise — the prompts live in the project's files); 422 unknown stage / malformed stage model (the registry's ONE pin rule); 403 insufficient scope | the project's `<project_dir>/kanbyte/prompts/<stage>.md` written (directory + file created as needed; the model persists in the file's F1-A frontmatter `model:` key); restore is CONTENT-ONLY (the stock content lands IN the file — the file remains, source badge reads `project` — the model selection is PRESERVED); resolution is uncached (the next trigger uses the edit) | none (file writes — the project's git history is the version log; the retired `stage_prompt_version_appended` kind is gone) | request channel (UI ⇒ `human-UI`; scoped token ⇒ its channel) | `api_prompts::the_index_lists_every_stage_resolved_with_its_source`, `api_prompts::a_project_file_customizes_its_stage_and_the_source_reads_project`, `api_prompts::a_put_writes_the_project_file_and_the_next_read_reflects_it`, `api_prompts::restore_default_writes_the_stock_content_into_the_project_file`, `api_prompts::the_read_paths_serve_the_model_alongside_content`, `api_prompts::a_put_with_a_model_writes_the_frontmatter`, `api_prompts::a_put_without_a_model_clears_the_frontmatter`, `api_prompts::restore_default_preserves_the_stage_model`, `api_prompts::the_prompt_write_pilot_ui_and_agent_paths_differ_only_in_actor` |

28 rows: every control mapped to ≥1 endpoint — the Update control's dedicated
endpoint (`POST /api/tickets/{reference}/update-prompt`) landed in the
adjudicated E2-FLAG-1 follow-up (see "Flagged gaps" for the resolved record);
the settings + theme rows landed with add-settings-page (the theme toggle was
client-only localStorage before — D3 migrated it to the settings store, so it
gained a parity mapping); the Assign control, the G4-closure card avatar, and
the settings Agents group landed with add-agent-registry; the launch-menu
rows (Reconnect + Start-new-session) landed with add-session-recovery; the
model-picker + flush-cache rows landed with add-file-driven-config (the
`opencode_model` discovery picker shared with the first-start wizard, and the
Developer group's config-cache flush); the Stage prompts section row landed
with add-stage-prompt-files (the settings pane's Save / Restore default + the
resolved reads — the prompts resource's first UI consumer, so its rows gained
a UI mapping and left the agent-API-only list); the directory-picker row
landed with enforce-config-dependencies Batch F (the project_dir inputs'
folder-icon button — a UI affordance, not agent-facing: the dialog appears on
the server host's display).

## Reverse coverage

Every endpoint of `src/routes/api.rs` maps to its trigger — a UI control
(parity: agents may call the same endpoint with a scoped token) or a
documented agent-API-only capability. Scope = the route's `require_scope`.

| Endpoint | Scope | Trigger |
| --- | --- | --- |
| `GET /api/version` | — (outside the auth group) | framework demo route (laravel-rust scaffold) |
| `GET /api/tokens` | tokens:admin | agent-API-only — credential administration (list, value-free) |
| `POST /api/tokens` | tokens:admin | agent-API-only — credential issuance (value shown once; bootstrap: seed token or HumanUi) |
| `DELETE /api/tokens/{id}` | tokens:admin | agent-API-only — credential revocation (idempotent; revoked ⇒ 401) |
| `GET /api/tickets` | tickets:read | UI board/card reads + agent listing (dual) |
| `POST /api/tickets` | tickets:write | Overseer/agent ticket creation + the board's **New Brief** affordance (Phase F-1; ticket-lifecycle R1 gives the Web UI creation rights for the opening Brief) — the board renders created Briefs. Minimal form (title + description); tags stay agent-generated (R3); F-2 may extend it |
| `GET /api/tickets/{reference}` | tickets:read | card anatomy (board-ui R2) + Done-card database reference (R7) + agent reads (dual) |
| `PATCH /api/tickets/{reference}` | tickets:write | agent-API-only — ticket content maintenance (ticket-lifecycle R1 fields; no board-ui control) |
| `DELETE /api/tickets/{reference}` | tickets:write | Red X confirmed delete (board-ui R3 / F3) |
| `POST /api/tickets/{reference}/restore` | tickets:write | agent-API-only — restore an accidental soft delete (ticket-lifecycle R4; GLOSSARY "Soft delete") |
| `POST /api/tickets/{reference}/review-prompt` | tickets:write | Review button (board-ui R4 / F8) — footer control row; Done cards render none (R7) |
| `POST /api/tickets/{reference}/update-prompt` | tickets:write | Update control (board-ui R3 / F3) |
| `POST /api/tickets/{reference}/green-light` | tickets:write | Green Light control (board-ui R5 / F3) |
| `POST /api/tickets/{reference}/create-spec` | pipeline:trigger | Create Spec (board-ui R3 / F3) |
| `POST /api/tickets/{reference}/create-tasks` | pipeline:trigger | Create Tasks (board-ui R3 / F3) |
| `POST /api/tickets/{reference}/go` | pipeline:trigger | Go (board-ui R3 / F3) |
| `POST /api/tickets/{reference}/brief-restart` | pipeline:trigger | Brief action (board-ui R3 / F3; ticket-lifecycle R7) |
| `POST /api/tickets/{reference}/review-outcome` | pipeline:trigger | agent-API-only — the Review-stage decision (pipeline-orchestration R3; no board control) |
| `POST /api/tickets/{reference}/test-outcome` | pipeline:trigger | agent-API-only — the Test-stage decision (pipeline-orchestration R3) |
| `POST /api/tickets/{reference}/execution-complete` | pipeline:trigger | agent-API-only — the auto-advance driver report (pipeline-orchestration R4) |
| `POST /api/tickets/{reference}/assign-agent` | tickets:write | the board's Assign control (board-ui; add-agent-registry) — sets/clears the ticket's assigned agent; Done cards render no control (409) |
| `POST /api/tickets/{reference}/reconnect-session` | tickets:write | the launch menu's Reconnect (board-ui; add-session-recovery) — restores the binding of a still-available session; Done cards render no launch control (409 stays API defense) |
| `POST /api/tickets/{reference}/restart-session` | tickets:write | the launch menu's Start-new-session (board-ui; add-session-recovery) — re-pairs a fresh session as a new run record; Done cards render no launch control (409 stays API defense) |
| `GET /api/tickets/{reference}/artifact` | tickets:read | card anatomy artifact rows (board-ui R2) + agent reads (dual) |
| `GET /api/tickets/{reference}/artifact/versions` | tickets:read | artifact version log (artifacts-and-todos R1) + agent reads (dual) |
| `GET /api/prompts` | prompts:read | Settings — Prompts section (source badge + resolved content + stage model per stage) + agent reads (dual; add-stage-prompt-files; the `model` field rode with refine-settings-prompts-and-stage-models) |
| `GET /api/prompts/{stage}` | prompts:read | the stage's resolved prompt (project file over embedded stock — content + source + model) + agent reads (dual) |
| `PUT /api/prompts/{stage}` | prompts:write | Prompts section's Save (markdown editor + model selector → the project file; body `{content, model?}` — the model persists in the file's frontmatter) + agent writes (dual; add-stage-prompt-files) |
| `POST /api/prompts/{stage}/restore-default` | prompts:write | Prompts section's Restore default (stock content → the project file — CONTENT-ONLY, the model selection is preserved) + agent restores (dual) |
| `POST /api/agent-runs/{id}/heartbeat` | runs:write | agent-API-only — run liveness (agent-integration R6; the F9 stall badge derives from it) |
| `GET /api/settings` | settings:read | settings page listing (board-ui add-settings-page) + agent reads (dual) |
| `PUT /api/settings/{key}` | settings:write | settings page draft-then-save (the pane footer's Save — one PUT per changed field; redesign-settings-page) + theme toggle (board-ui add-settings-page / add-theme-toggle D3) + agent writes (dual) |
| `DELETE /api/settings/{key}` | settings:write | settings page clear/reset (removes the kanbyte.env entry — falls back to the built-in default) + agent clears (dual) |
| `GET /api/models` | settings:read | the settings model picker + the first-start wizard's discovery (dual; add-file-driven-config D8) — proxies the OpenCode model listing + default through kanbyte (the password stays env-only server-side) |
| `POST /api/settings/flush-cache` | settings:write | the settings Developer group's flush-config-cache button (add-file-driven-config D3/D8) — re-reads a hand-edited kanbyte.env into the config cache (no file watcher) |
| `POST /api/settings/pick-folder` | settings:write | the folder-icon button beside the project_dir inputs (the guidance dialog + the Project section — enforce-config-dependencies Batch F): the platform's native OS directory dialog, server-side (browser-first is NOT POSSIBLE — design.md §Batch F); a UI affordance — NOT agent-facing (the dialog appears on the SERVER HOST's display — the local-browsing premise, decision 22) |
| `GET /api/agents` | agents:read | the settings Agents group listing + the board Assign dropdown's source (dual; add-agent-registry D1 — disabled entries included, the client filters the pool) |
| `POST /api/agents` | agents:write | the settings Agents group's inline add (dual) |
| `PATCH /api/agents/{name}` | agents:write | the settings Agents group's inline edit / disable (dual) |
| `DELETE /api/agents/{name}` | agents:write | the settings Agents group's remove (dual; an assignment naming a removed agent degrades to the documented fallback — no FK) |
| `GET /api/events/stream` | tickets:read | UI SSE live updates (F7 / decision 4) + agent tail (dual) |
| `GET /api/todos` | todos:read | card anatomy todo rows (board-ui R2) + agent listing (dual) |
| `POST /api/tickets/{reference}/todos` | todos:write | agent-API-only — todo creation is AGENT-DRIVEN: the UI has no "add todo" control (agents populate todos, matching the flow; add-todo-creation D4); the dual-path parity leg is `api_todo_creation::the_ui_and_agent_paths_differ_only_in_actor_on_todo_creation` |
| `PATCH /api/todos/{todo_id}` | todos:write | the description edit (blockers/refinements recorded on todo items) — dual: the in-progress todo popup's "Edit description…" control (fix-board-control-gaps) + agent writes. The UI control's scope is intentionally narrower than the endpoint's: record-only/future/complete rows stay display-only in the UI, while record-only todos still ACCEPT the edit via the AGENT path (Review/Test record findings and blockers on todo items — findings are record-only); the dual-path scope is therefore NOT "UI and agent accept identical todo sets". The same dual-path parity leg as the create endpoint above |
| `PATCH /api/todos/{todo_id}/status` | todos:write | agent-API-only — the todo status lifecycle (artifacts-and-todos R2/R3; executing agents drive it; record-only marking by review agents) |
| `POST /api/todos/{todo_id}/pause` | todos:write | todo popup pause (board-ui R6 / F4) |
| `POST /api/todos/{todo_id}/resume` | todos:write | todo popup resume (board-ui R6 / F4) |
| `POST /api/todos/{todo_id}/message` | todos:write | todo popup send-message (board-ui R6 / F4) |
| `GET /api/tickets/{reference}/history` | tickets:read | History dropdown (board-ui R2 / F6) |
| `GET /api/board` | tickets:read | board view + tag filter (board-ui R1 / F1) |

**Agent-API-only endpoints (11)** — legitimate: they serve an agent
capability, not a board control: `GET /api/tokens`, `POST /api/tokens`,
`DELETE /api/tokens/{id}` (credential administration),
`PATCH /api/tickets/{reference}` (content maintenance),
`POST /api/tickets/{reference}/restore` (restore channel),
`POST /api/tickets/{reference}/review-outcome` +
`POST /api/tickets/{reference}/test-outcome` +
`POST /api/tickets/{reference}/execution-complete` (the agent API drives the
pipeline past Review/Test to Done), `POST /api/agent-runs/{id}/heartbeat` (liveness /
F9), `PATCH /api/todos/{todo_id}/status` (the executing agents drive todo
lifecycle), `POST /api/tickets/{reference}/todos` (todo creation —
agent-driven, add-todo-creation; see the addendum below). `PATCH
/api/todos/{todo_id}` left this list with fix-board-control-gaps (the
description edit is dual: the in-progress popup's edit control + agent
writes). The stage-prompt resource left this list with add-stage-prompt-files
(the Settings Stage prompts section is its UI consumer — reads AND writes are
dual; the versions endpoint is retired — the project's git history is the
version log). `POST /api/tickets`
has no board-ui control either but is NOT agent-only in spirit (ticket-lifecycle R1: the Web UI/Overseer creates the opening Brief) — its trigger is documented above.

## Contract harness (the dual-path comparison)

The API-path comparison scaffolding lives in `tests/contract/parity.rs`
(module `parity`, included by `tests/contract.rs`), with the two api-parity
R2 pilots in `tests/contract.rs`:

- **`contract::the_stage_trigger_pilot_ui_and_agent_paths_differ_only_in_actor`**
  — the stage trigger (create-spec) via both channels on equivalent state.
- **`contract::the_todo_pause_pilot_ui_and_agent_paths_differ_only_in_actor`**
  — todo pause (then resume) via both channels on equivalent state.

The harness owns the normalization rules (the CONTRACT):

1. **References normalized**: every `KB-{n}` → `<REF>`, every `todo-{n}` →
   `<TODO>`, replacement descending (no stray digits). The two paths mint
   different references, so state and events are compared normalized.
2. **Event frames**: `(kind, stage, normalized detail)` — the actor is
   EXCLUDED from the frame and checked separately.
3. **State snapshots**: ticket (stage, status, normalized title/description,
   tags) + todo (status, assigned agent, lineage) snapshots compared per
   ticket.
4. **The assertion**: identical frame sequences AND side A recorded exactly
   `human-UI` on every event while side B recorded exactly its agent channel
   — ONLY the actor differs (api-parity R2).
5. **Run ids normalized** (the recovery pilots): a JSON event detail's
   `run_id` → `<RUN>` — the two paths also mint different run ordinals
   (the DB sequence), the same reason as references. JSON-key
   scoped: bare numbers elsewhere in a detail are untouched. The G4 Playwright
   parity pilots carry no run ordinal, so their leg reimplements rules 1–4
   (the recovery e2e leg is a click-through, not a dual-path pilot).

**G4 reuse**: the Playwright leg cannot import the Rust module, so it
reimplements rules 1–4 in the e2e suite against the SAME parity endpoints
(the UI path drives the browser; the API path drives the endpoints with a
token). This module is the reference implementation; the rules above are the
pinned contract both legs share. The Playwright leg lives in
`e2e/helpers/parity.ts` (rules 1–4) + `e2e/contract.spec.ts` (the two R2
pilots); one documented widening — the ordinal guard is 9999 there (the suite
accumulates references across the whole run on one shared database) vs the
module's 40 — the descending-replacement semantics are identical.

## Flagged gaps

- **E2-FLAG-1 — the board-ui R3 Update control had no dedicated parity
  endpoint. RESOLVED** (adjudicated follow-up): the control now maps to its
  dedicated parity endpoint `POST /api/tickets/{reference}/update-prompt`
  (tickets:write) — a prompt to the agent executing the ticket, logged as a
  `message_injected` event with the update-specific detail
  ("update prompt to the executing agent: …") and delivered best-effort to
  the owning agent (fail-soft). The adjudication: a dedicated endpoint
  rather than a review-prompt reuse — reusing the R4 channel would log a
  misleading detail for an update instruction. The forward row and the
  reverse-coverage table carry it; `tests/api_update_prompt.rs` carries the
  guards and `tests/contract.rs` the dual-path parity pilot.

## Phase F-2 addendum — board page display props (no new endpoints)

Phase F-2 (the interactive half) added NO endpoints — every control wires the
forward-matrix rows above. Two additions ride the WEB Board page (outside the
API surface, documented here so the matrix stays complete):

- **Stall badge prop (F9).** The board page handler renders an additive
  `stalledTickets` prop: the ticket references whose agent run the sweep has
  marked stalled, read through the application supervisor service (one small
  additive read method — no behavior change anywhere). This is the derived
  display state the F9 forward row already pins (no dedicated endpoint); the
  SSE stream's `stall_detected` / recovery events trigger the debounced board
  reload that picks the badge up. Run liveness itself stays the agent-side
  heartbeat endpoint above.
- **Control wiring.** The F-2 card controls (green light, create spec/tasks,
  go, update, brief, red X, review prompt, todo pause/resume/message) call
  their forward-matrix endpoints exactly as mapped; errors (409/422/401/403)
  surface the API's message through the board's toast channel. The UI never
  pre-gates beyond the payload's stage/status display state.

## Todo-creation addendum (add-todo-creation)

Todo creation and description editing landed as two endpoints —
`POST /api/tickets/{reference}/todos` (create: ensures the ticket's
artifact, mints the never-reused todo id, logs `todo_created`) and
`PATCH /api/todos/{todo_id}` (description edit: logs
`todo_description_updated`; the artifact versions stay untouched) — both
todos:write. Creation stays agent-API-only; the description edit is DUAL
since fix-board-control-gaps (the in-progress todo popup's "Edit
description…" control — record-only/future/complete rows stay display-only
in the UI; record-only todos still accept the edit via the agent path).
The UI has NO "add todo" control: the agents populate todos (the
Tasks stage tasks out the spec; Review/Test record findings and blockers on
the todo items), matching the flow — so the forward matrix carries no new row
(there is no board-ui control to map) and the reverse-coverage rows carry the
trigger. The dual-path parity leg (identical state + event shape via the
no-token HumanUi path and the scoped-token agent path, only the actor
differing — api-parity R2) lives in
`tests/api_todo_creation.rs::the_ui_and_agent_paths_differ_only_in_actor_on_todo_creation`;
the contract-harness pilots in `tests/contract.rs` are untouched (the change
is additive).

## Manual verification (E gate)

- Route surface parsed from `src/routes/api.rs`: 49 scoped routes +
  `GET /api/version` (auth-group-exempt).
- Verified route count: 50
- Forward matrix: 28 rows — every control mapped to ≥1 endpoint (the Update
  control's dedicated endpoint landed in the adjudicated E2-FLAG-1
  follow-up; the settings + theme rows landed with add-settings-page; the
  Assign control, the G4-closure card avatar, and the settings Agents group
  landed with add-agent-registry; the launch-menu rows landed with
  add-session-recovery; the model picker + flush-cache landed with
  add-file-driven-config; the Stage prompts section landed with
  add-stage-prompt-files; the directory picker landed with
  enforce-config-dependencies Batch F).
  Control families mapped: board-ui R1 (board view), R2 (card anatomy +
  History dropdown), R3 (Create Spec, Create Tasks, Go, Update, Brief action,
  Red X delete), R4 (Review button), R5 (Green Light), R6 (todo
  pause/resume/send-message), R7 (Done card), F9 (stall badge); plus F7 (SSE
  live updates), the settings affordance + settings page, the theme
  toggle (add-settings-page / add-theme-toggle D3), the Assign control +
  card avatar + settings Agents group (add-agent-registry), the model picker +
  flush-cache (add-file-driven-config D8/D3), the Stage prompts section
  (add-stage-prompt-files), the directory picker (enforce-config-dependencies
  Batch F — a UI affordance on the project_dir inputs, not agent-facing).
- Reverse coverage: all 50 endpoints mapped to a trigger (11 agent-API-only,
  listed above; 1 framework route). The five add-agent-registry endpoints are
  all DUAL (the settings Agents group + the board Assign control write through
  the same doors agents do — decision 9); the two add-session-recovery
  endpoints are DUAL too (the launch menu's Reconnect / Start-new-session and
  the agent API's recovery calls); the model-discovery endpoint is DUAL (the
  settings model picker + the first-start wizard read the same door agents do);
  the four stage-prompt endpoints are DUAL too (the Settings Stage prompts
  section and agents travel the same doors — add-stage-prompt-files).
- Automated check: `cargo test --test parity_matrix_coverage` (five tests:
  routes documented, no phantoms, controls mapped, reverse triggers, tally).