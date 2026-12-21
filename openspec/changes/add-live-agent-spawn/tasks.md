# Tasks

Trait-first, TDD order per owner directive: domain event kind → infra adapter → config → application service → HTTP wiring → docs → gates → live smoke.

## 1. Domain: spawn-failure audit event

- [x] 1.1 Add `AgentSpawnFailed` variant to `EventKind` (`src/domain/event_log.rs`) with a doc comment (fail-soft audit of a failed live spawn; beyond history-and-event-log R1 like `StageActionRefused` — it audits an attempted effect, not a state change) (done: variant added after `StageActionRefused` with the audit-not-state-change doc comment; module doc notes it as beyond R1)
- [x] 1.2 Map it both directions in `src/infra/sqlite/mapping.rs` (`agent_spawn_failed`, no payload) + extend the mapping round-trip test (done: `agent_spawn_failed` mapped both directions; `event_log_records_every_kind_in_append_order` extended 21→22 kinds with the rationale message updated)

## 2. Infra: real herdr adapter (closes gap G3)

- [x] 2.1 Implement `RealHerdr` in `src/infra/herdr/mod.rs` per design L8: `HERDR_BIN` from config, `tab create --label <name> --no-focus` / `tab close <id>` via `std::process::Command`, JSON reply parsing (`result.tab.tab_id`), internal `u64`↔tab-id registry, `archive_session` = close all tabs labeled with the session name, fail-soft (tracing::warn + synthetic id / no-op) on any herdr or parse failure; implement `app::domain::herdr::Herdr` (done: `RealHerdr` with a `u64`→(herdr tab id + session label) registry — the label half drives `archive_session`'s filter; missing bin / non-zero exit / unparseable reply all warn + degrade to synthetic handle / no-op, never panic)
- [x] 2.2 Unit tests with a fake herdr script (shim on `HERDR_BIN` emitting canned JSON): open registers + returns a handle, close closes + deregisters, double-close is a no-op, archive_session closes matching tabs only, herdr-down path is warn + no-op (no panic) (done: 5 shim-script tests; the shim logs invocations + mints `w7:t<N>` ids. Note: the shim dir does a quiet warm-up exec with retries — exec-ing a file moments after `fs::write` transiently fails `ETXTBSY` on this kernel (~2% of iterations, reproduces in a minimal 8-thread program), so the warm-up keeps the test spawns deterministic; the real installed `herdr` binary is unaffected)

## 3. Config

- [x] 3.1 Extend the `Kanbyte` config section (`src/config/services.rs`): `live_spawn` (`KANBYTE_LIVE_SPAWN`, default false), `high_thinking_available` (`KANBYTE_HIGH_THINKING`, default true), `api_base_url` (`KANBYTE_API_BASE`, default `http://127.0.0.1:8000/api`). Check the installed laravel-rust `Section` macro docs first (`.agents/skills/writing-laravel-rust-apps`) for bool env support; fall back to a parsed string if unsupported (done: bool env support verified in the installed 0.4.0 source — `Env::get::<bool>` parses true/1/on/yes and false/0/off/no, invalid values refuse to start — so plain `bool` fields with `default =` work; no string fallback needed)
- [x] 3.2 Document the new vars + `OPENCODE_PASSWORD`/`KANBYTE_SEED_TOKEN` usage in `.env.example` (never real values) (done: live-spawn block added (flag/thinking/API base), `HERDR_BIN` stale "stub-first" comment corrected, N2 secrets block now documents both credentials' roles incl. the connection-header embedding)

## 4. Application: LiveSpawnService

- [x] 4.1 New `src/application/live_spawn.rs`: generic core `spawn_for_stage_with<D: SessionDriver>(&self, driver, herdr: &mut dyn Herdr, ticket_ref, actor)` running the L2 sequence (archive_previous_stage → create_session → accept_ticket → spawn_roster with the L3 stage→RosterKey map + deterministic names (L4 guard: caller checks runs first) → send_prompt with the L6 connection header); concrete `try_spawn(&self, ticket_ref, actor)` checking the `KANBYTE_LIVE_SPAWN` flag + the no-runs guard, building the real `OpenCodeAdapter` + `RealHerdr`, and fail-soft recording `AgentSpawnFailed` + tracing::warn on any error (L7) (done: core is a `&self` method generic over the driver; the herdr port carries `+ Send` because the Go handler's future must be Send — `accept_ticket`/`spawn_roster`/`archive_previous_stage` signatures gained `+ Send` too (source-compatible: every caller passes a concrete Send adapter); missing stage prompt fails closed → audited)
- [x] 4.2 Deterministic naming: owning short title from the ticket title (first words, truncated); roster names from a small pool seeded by the reference hash (design L2/L4 — reproducible across retries) (done: short title = first 3 words truncated to 24 chars; names = consecutive pool entries seeded by the reference's FNV-1a hash — NOT `DefaultHasher`, whose `RandomState` is per-process; unit-tested for determinism + distinctness)
- [x] 4.3 Tests (`tests/live_spawn.rs`, fakes per the B8 pattern in `tests/agent_integration.rs`): happy path (owning run + roster runs + tabs + prompt delivered + events), flag off → no spawn, retry with existing runs → no-op, driver failure → `AgentSpawnFailed` event recorded and no panic (done: 7 tests — happy path on fakes, flag-off no-op (dead-port canary), existing-runs guard, dead-port fail-soft audit, plus both Go HTTP contracts (flag-off state-only; flag-on + dead server still 200 + audited); fail-soft tests point `OPENCODE_API_URL` at 127.0.0.1:1 so they never reach a live server)

## 5. HTTP: wire the Go handler

- [x] 5.1 `src/http/handlers/pipeline.rs::go` — after `start_execution` succeeds, call `LiveSpawnService::try_spawn` (fail-soft: its result never fails the request); keep the handler lean (done: one call + doc note after `start_execution`; `try_spawn` returns Ok by contract, result intentionally unhandled)
- [x] 5.2 Feature test: `POST /api/tickets/{ref}/go` on a Pending Tasks ticket with the flag off → 200, ticket In-progress, no agent runs, no spawn events (hermetic) (done: `go_without_the_flag_is_state_machine_only` (flag off → 200 + in-progress + zero runs + only `stage_triggered`) and the flag-on counterpart `go_returns_ok_when_the_live_spawn_fails` (dead-port server → still 200 + `agent_spawn_failed` audited, proving the request never fails))

## 6. Docs

- [x] 6.1 `docs/AGENT_API.md`: Go's spawn behavior (flag, sequence, fail-soft, `AgentSpawnFailed` event); connection-header note (done: §3.2 go row + a "Live agent spawn on Go" block (flag, sequence, header, idempotency, fail-soft); §4 event table gains `agent_spawn_failed`)
- [x] 6.2 `GLOSSARY.md`: add only if a new term is introduced (append-only) (done: new "Live agent spawn (add-live-agent-spawn)" section appended — **Live spawn** + **Connection header** terms)

## 7. Gates + live smoke

- [ ] 7.1 `cargo test` (full), `cargo fmt`, `cargo clippy --all-targets`, `npm run types:check` (frontend untouched — expect clean), `openspec validate add-live-agent-spawn --strict`
- [ ] 7.2 Live smoke (owner runs this after review): `.env` with `OPENCODE_API_URL`/`OPENCODE_PASSWORD`/`KANBYTE_SEED_TOKEN`/`KANBYTE_LIVE_SPAWN=true`; drive KB-1's chain to a Tasks ticket, press Go, verify: OpenCode session created (GET :49374/api/session), herdr tabs listed, `agent_runs` rows + `opencode_session_id` persisted, `SubAgentRenamed`/`SubAgentSpawned` events on History; then archive the smoke session + close its tabs

## 8. Review finding: prompt seeding gap (closed in this change)

- [x] 8.1 Review found `StagePromptStore::seed_if_empty` had no production caller — on a fresh install `current(stage)` is `None`, so live spawn fail-closed and `GET /api/prompts` read empty. Closed: lazy self-heal in the spawn core (seed idempotently + retry once when the stage prompt is missing)
- [x] 8.2 `kanbyte:seed-prompts` console command (`src/console/seed_prompts.rs`) — explicit fresh-install seeding (`cargo run -- kanbyte:seed-prompts`); idempotent, prints the seeded count
- [x] 8.3 Self-heal test (`tests/live_spawn.rs::spawn_self_heals_an_unseeded_prompt_store`): unseeded store → spawn delivers the stage prompt → store seeded, re-seed is a no-op

## 9. Review findings round 2 (owner critique)

- [x] 9.1 herdr tab archival was broken across requests: `RealHerdr` is built fresh per `try_spawn` and its `u64`↔tab-id registry is per-instance, so the NEXT stage's `archive_previous_stage` found nothing to close — previous-stage tabs accumulated forever (R4's "close their herdr tabs" never happened in the live flow). Fix: stateless archival via the CLI (done: `archive_session` now parses `result.tabs` from `herdr tab list` and closes every label match via `tab close <tab_id>` — registry-independent, fail-soft (list failure / unparseable reply → warn + no-op); `open_tab`'s registry keeps serving intra-instance `close_tab` (unknown-handle no-op unchanged); module doc describes L8 as built; shim tracks open tabs + answers `tab list`; new cross-instance test (fresh instance archives the predecessor's tab by label); existing archive test updated for the `tab list` call — 6 herdr unit tests green)
- [x] 9.2 Spawned runs could never heartbeat → guaranteed false stall badges: the connection header gave the owning agent no run id / endpoint (the only run route is `POST /api/agent-runs/{id}/heartbeat`, no discovery), so 5 minutes after every Go the sweep marked the run stalled and entered nudge/regenerate; roster runs too (agent-integration R6). Fix: the header carries the owning run id + heartbeat endpoint + roster run ids (done: `spawn_for_stage_with` captures `accept_ticket`'s `AgentRunView` + `spawn_roster`'s runs; `connection_header` takes the owning run id + roster ids and adds the two heartbeat lines after the auth line (roster line only when non-empty; warn-when-no-token kept); happy-path test asserts the header ids match the runs persisted via `AgentRunRepository.for_ticket`; self-heal test asserts the header still names the ticket; AGENT_API.md + GLOSSARY updated)
## 10. Live-smoke finding: model pinning for spawned sessions

- [x] 10.1 Live smoke found the OpenCode server's default model (`laptop-strata` → `127.0.0.1:8090`) unreachable from this host — the spawned owning agent retried with ECONNREFUSED and could never think. Fix: `OPENCODE_MODEL` (`providerID/modelID`) config pins the model on `create_session` AND `spawn_sub_agent` (children do not inherit the parent's model); unset → server default; malformed → warned, no override
- [x] 10.2 `.env.example` documents `OPENCODE_MODEL`; unit tests pin the parse (slash-bearing ids intact; unset/malformed → no override)
