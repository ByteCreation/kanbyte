# Tasks

## 1. Domain layer (trait-first — decision 13)

- [x] 1.1 `src/domain/opencode.rs`: `SessionDriver::session_available(session_id) -> bool` (exists + not archived; fail-soft reads) + trait tests with the fake driver; `src/domain/event_log.rs`: additive `SessionRecovered` event kind (`{action: reconnected|restarted, run_id, session_id?, model?}`) — mapping.rs BOTH directions + round-trip tests
- [x] 1.2 `src/infra/opencode/mod.rs`: `session_available` implementation (GET `/api/session/{id}`; map the documented session shape — archived/missing/endpoint-failure → false) + shim tests (200-not-archived, 404, archived, failure)

## 2. Recovery service + parity API

- [x] 2.1 Recovery logic (new `SessionRecoveryService` or extension of the agent-integration service — builder's discretion; behavior fixed by the spec): reconnect (availability check → `ensure_workspace` + `open_tab_in_workspace` + `agent start --session` → `attach_herdr_tab` (clear stale handle first); idempotent no-op when already bound; no prompt) + restart (fresh session on chosen model or the pin chain → new run record carrying the ticket history — the regeneration pattern — + tab restoration; fail-soft herdr)
- [x] 2.2 Routes + handlers: `POST /api/tickets/{ref}/reconnect-session` + `POST /api/tickets/{ref}/restart-session` (tickets:write; `{run_id?}` default owning run; 404 unknown ticket/run, 409 Done / unavailable-reconnect, 422 malformed model) + feature tests for every branch (403/404/409/422, happy paths, idempotency, `session_recovered` events)

## 3. Automatic-recovery parity (`agent_supervisor.rs`)

- [x] 3.1 `create_regenerated_run` gains the herdr tab restoration (the supervisor's recovery path takes the herdr port — plumbing like the Go path; tab opened in the ticket's workspace bound to the new session; fail-soft — herdr failure never fails the regeneration); `StallDetected`/`StallRecoveryAttempted` + the ledger stand unchanged; tests: regenerated run carries a tab; tab failure still regenerates

## 4. Web UI (board-ui)

- [x] 4.1 `RocketIcon` (launch) in `icons.tsx`; launch control on actionable cards' footer control row (`data-slot="card-footer-controls"`, grouped with the stage controls/Review/X); Done cards render none (R7)
- [x] 4.2 Session-management menu component: the ticket's runs (owning first, then live roster runs) with status/session-name/tab-presence/availability; per-run Reconnect (enabled when available) + Start-new-session; model choice (registry pins + global default); current endpoint read-only; writes reload + shared toast channel; reconnect-409 → offer restart; keyboard-operable (real buttons, labels, `data-testid`s)
- [x] 4.3 Board payload carries per-card run summaries (id, session name, status, has_tab — single fetch, no N+1, the registry-icon-map pattern); `npm run types:check` + `npm run check` clean on owned files

## 5. Docs + parity gates (same change — api-parity R3)

- [x] 5.1 `docs/parity-matrix.md`: rows for the two endpoints + the launch menu control; `tests/parity_matrix_coverage.rs` UPDATED GREEN (route delta — two new routes + documented tally)
- [x] 5.2 `docs/AGENT_API.md`: the two endpoints + `session_recovered` event-category row; `docs/click-through-checklist.md`: launch-menu rows (reconnect/restart/model-choice/Done-suppression); `GLOSSARY.md` ADD-ONLY (session recovery; reconnect; restart session; launch menu)
- [x] 5.3 `openspec validate --all --strict` green

## 6. Dual-path + e2e

- [x] 6.1 Cargo contract legs: reconnect + restart (UI vs API identical state + `session_recovered` frames, actor-only difference)
- [x] 6.2 Playwright: launch menu click-through — menu lists runs with state; reconnect a tab-closed session → tab restored + event in History; restart with a model choice → new run + tab + event; reconnect-refused → offer restart; Done card renders no launch control. REVIEWER NOTE: after a restart with the old tab still open, two herdr tabs can carry the same LABEL (labels aren't keys; the FNV-1a suffix keeps agent NAMES unique) — no action needed, just don't be surprised in e2e

## 7. Close-out

- [x] 7.1 Done-checklist: availability detection; reconnect idempotent + guarded; restart re-pairs + prompts history; automatic recovery tab-restored; menu complete; full `cargo test` + Playwright green; additive commit
- [x] 7.2 SEQUENCING (owner's instruction): the builder works out parallel vs queue — this change overlaps `align-agent-lifecycle` + `add-session-naming` (supervisor/live-spawn/domain/agent.rs) and landed `fix-board-control-gaps` (TicketCard footer row); if parallel, coordinate those files (land one, rebase the other); queueing behind the current queue is the safe default