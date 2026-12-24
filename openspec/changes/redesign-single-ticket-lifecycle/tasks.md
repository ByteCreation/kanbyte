# Tasks

Single-ticket lifecycle replacement. Order: domain → engine → migrations → agent wiring → serializers → tests → GLOSSARY → gates. **Engine work starts only after the owner approves the design.**

## 1. Domain & status model

- [x] 1.1 `src/domain/ticket.rs`: drop `TicketStatus::Closed`; keep `Stage` unchanged. Update `is_terminal` (Done only) and every lifecycle match arm.
- [x] 1.2 Retire the dead chain concept (**owner-confirmed: delete**): `src/domain/ticket_chain.rs` (`TicketChain` trait), `src/infra/sqlite/chain.rs`, `src/models/ticket_edge.rs` become unreachable once chain edges stop being written — remove them and their `mod` exports. *(The `ticket_edges` table + its migration stay, rows inert, per design §Migration — only the unreachable Rust trait/model is deleted, no data loss.)*
- [x] 1.3 Update domain unit tests asserting `Closed` / chain traversal (ticket-chain tests, ticket-status tests).
- [x] 1.4 Retire dead event kinds: `EventKind::TicketClosed` / `ReworkTicketCreated` (`src/domain/event_log.rs`) are never emitted under single-ticket — remove them (or mark deprecated) and update every match arm / serializer / history renderer that references them.

## 2. Engine — in-place stage advancement (`src/application/pipeline.rs`)

- [x] 2.1 Replace `generate_successor(predecessor, next_stage, status, actor)` with `advance_stage(ticket, next_stage)`: set `ticket.stage`, emit the stage-triggered event; no new ticket, no close, no chain edges, no chain-root.
- [x] 2.2 Re-point every trigger to `advance_stage`: create-spec (Brief→Spec), create-tasks (Spec→Tasks), execution-complete / trigger-review (Tasks→Review), review-pass (Review→Test), test-pass (→Done).
- [x] 2.3 `create_rework_ticket` → step the ticket **back to Tasks** (stage=Tasks, status InProgress) with finding-lineage todos; no new ticket.
- [x] 2.4 `restart_via_brief` → **reset** the ticket to Brief (stage=Brief, status=Pending), append a fresh Brief artifact version; no new ticket; history preserved (events + versioned artifacts).
- [x] 2.5 Idempotency: `existing_successor` → stage-position check ("already at / past this stage?").
- [x] 2.6 Remove chain-edge writes (`Generated`/`ClosedBy`/`Origin`) and the `chain_root` lookup; drop the `TicketChain` dependency from pipeline.rs.
- [x] 2.7 Auto-advance: an ungated completion triggers the next stage action **on the same ticket** (actor `auto`); gates still stop progression.

## 3. Schema & migrations (forward-only)

- [x] 3.1 `artifacts`: migration dropping `unique(ticket_reference)` and adding `unique(ticket_reference, stage)` — one ticket owns one artifact per stage. Existing one-per-ticket rows stay valid.
- [x] 3.2 `tickets`: table-rebuild migration dropping `'closed'` from the status `CHECK` (SQLite cannot alter a CHECK in place). Pre-production: no real `closed` rows to reconcile.
- [x] 3.3 `ticket_edges`: no schema change; stop writing (rows inert). Confirm no migration drops the table.
- [x] 3.4 Update models / mapping for the new status set + artifact uniqueness (`src/models/ticket.rs`, `src/infra/sqlite/mapping.rs`).

## 4. Agent integration — naming, workspace, roster, routing

- [x] 4.1 Session naming (`src/application/agent_integration.rs`, `live_spawn.rs`): lifetime `{ref} KANBYTE` (drop the chain-root "Brief"); stage `{ref} {Stage} {ROLE}`. Update naming tests (e.g. `KB-7 Brief KANBYTE` → `KB-7 KANBYTE`).
- [x] 4.2 Workspace: the single `{ref}` herdr workspace houses the ticket's whole life — created on first spawn, reused across every stage, closed at Done. Remove per-stage-ticket workspace logic.
- [x] 4.3 Rework uniqueness: archive the outgoing Tasks roster before the new one lands, so no two live sessions share a name on the one ref.
- [x] 4.4 **Work routing (owner directive):** spec authoring → `SPEC-WRITER`; execution → `TASK-EXECUTOR` (the execute-stage specialist). The lifetime agent owns/coordinates; roster specialists do the stage work. Wire stage prompts so each stage's work is briefed to its specialist.
- [x] 4.5 Done close: close every live agent of the ticket (final roster + lifetime), close the ticket's workspace, soft-archive the owning session (`owning_session_archived` event); fail-soft + idempotent.
- [x] 4.6 Remove the "ticket workspaces outlive ticket completion" behavior — the workspace now closes at Done.
- [x] 4.7 Make the roster idempotency guard **liveness-aware**: `target_roster_spawned` (`src/application/live_spawn.rs:397`) must filter to non-archived (live) runs, so a stepped-back ticket's archived roster does NOT permanently no-op the rework Go (audit H3). Archive-then-respawn frees the roster name.

## 5. Serializers & board

- [x] 5.1 `src/http/handlers/serializers.rs`: drop `Closed` from status serialization; remove chain fields (successor / predecessor / chain-root) from ticket + board payloads.
- [x] 5.2 Board: confirm `board_columns` groups by `Stage` (data shape unchanged) — a card moves columns as its stage advances. No rendering change expected.
- [x] 5.3 Remove dead `TicketChain` / `ticket_edge` serialization if it is surfaced in API responses.
- [x] 5.4 Update agent-facing docs in the same change (api-parity R3): `kanbyte/docs/parity-matrix.md` (status enum, "Brief `closed`; Spec ticket born `pending`", "in-progress until its successor is generated", "a NEW Brief ticket `Restart from {reference}`") + `kanbyte/docs/AGENT_API.md` (status enum with `closed`, create-spec/go/brief-restart chain semantics, `{root ref} Brief KANBYTE` naming, chain close) — re-anchor to the single-ticket model.

- [x] 5.5 Chain-wording cleanup pass (audit L1/L2/M1, cosmetic — rides with the implementation): re-anchor wording-only chain references in otherwise-unchanged requirements (artifacts-and-todos "an original and a rework ticket"; agent-integration "Terminal archival is audited" → "at chain close"); board-ui "stage ticket type" → "stage"; e2e "Live-agent leg" "execute the chain" → "execute the ticket's stages". Stale `## Purpose` lines (ticket-lifecycle, pipeline-orchestration, agent-integration) need a separate Purpose touch — deltas do not rewrite Purpose on merge.
- [x] 5.6 **SEMANTIC (not cosmetic)** — agent-integration "Live stage-execution spawn": the requirement says Go "SHALL … create the ticket's owning KanByte agent, pair it through its owning agent run", which contradicts the lifetime-agent model (the lifetime agent is created at Brief per "Lifetime ticket agent"; GLOSSARY SUPERSESSION NOTE: "only the owning agent's lifetime and the prompt's delivery target change"). Re-anchor the requirement body: Go spawns the stage roster + delivers the versioned prompt to the ticket's EXISTING lifetime-agent session; it SHALL NOT create or re-pair an owning agent. Re-anchor its "Go spawns the owning agent and roster" scenario accordingly (Go no longer spawns the owning agent). *(SPEC-REVIEWER residual 2, 2026-12-24.)*

## 6. Tests

- [x] 6.1 Update hermetic unit tests in lockstep (pipeline transitions, status lifecycle, artifact uniqueness, naming, workspace, Done close).
- [x] 6.2 Re-point the e2e flow suite from the chain (KB-1→KB-2→…) to the single-ticket model (KB-1 advances stages; one workspace; one lifetime agent).
- [x] 6.3 Rework + Brief-restart e2e: step back to Tasks / reset to Brief on the same ref; history preserved.
- [x] 6.4 Strays 0/0 before and after every run (no live agents as a side effect of testing).

## 7. GLOSSARY (in place, per resolved decision #2)

- [x] 7.1 `Ticket`: the unit of work that advances through stages in place on one reference (no chain).
- [x] 7.2 `Chain`: retire the term (drop the entry; `## Ticket & chain` header → `## Ticket`).
- [x] 7.3 Stage terms: "Brief / Spec / … / Done ticket" → stages of the one ticket.
- [x] 7.4 `Rework cycle`: steps the ticket back to Tasks and re-runs the full Tasks→Review→Test path; no new ticket; a test failure does not skip Review.
- [x] 7.5 `Brief (action)`: resets the ticket to Brief, history preserved; no new ticket.
- [x] 7.6 `Naming convention`: lifetime `{ref} KANBYTE`, stage `{ref} {Stage} {ROLE}` (fixes the stale `<REF> <ROLE-IN-CAPS> <name>`).
- [x] 7.7 Consistency pass: `Finding`, `Rework lineage`, `Done ticket`, `AgentRun`, `Board`, `KanByte agent` wording.
- [x] 7.8 Re-anchor retired-behavior terms in place (audit M5): `Pipeline engine`, `Stage outcome`, `Execution-complete report`, `Terminal archival` / `owning-session archival`, `Lifetime ticket agent` ("chain ROOT", "idempotent per chain"), `Chain-close cleanup`, `Ticket workspace` ("NEVER closes a workspace — including at Done"), `Session naming` / `Session identifier` / `Ticket type` (owning `"K-7 Brief KANBYTE"` → `KB-1 KANBYTE`), `Full-flow e2e suite` ("eleven tickets"), `Event / event log` ("closes, rework creation").

## 8. Gates & deploy

- [x] 8.1 `cargo fmt` + `cargo clippy` clean.
- [x] 8.2 `cargo test` — 0 failed.
- [x] 8.3 `npm run types:check` + `check` + `build` green.
- [x] 8.4 `openspec validate --all --strict` green.
- [x] 8.5 Playwright e2e green; strays 0/0.
- [x] 8.6 Rebuild + redeploy dev :8000 (`pgrep -x kanbyte` → `kill` → `setsid nohup env SERVER_HOST=0.0.0.0 ./target/debug/kanbyte serve`); scheduler sweep stays OFF.
- [x] 8.7 Commit + push (parent reviews the uncommitted change first).