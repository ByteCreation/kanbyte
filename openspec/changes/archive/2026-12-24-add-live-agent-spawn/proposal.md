# Proposal

## Why

The foundation landed the agent-integration machinery — owning-agent acceptance (R1), roster spawn with the thinking policy (R2/R3), previous-stage archival (R4), versioned stage prompts (R5) — fully tested at the service layer, but nothing in production triggers it: `spawn_roster` / `accept_ticket` / `archive_previous_stage` have zero production call sites, no `AgentRun` is ever created, and OpenCode delivery is fail-soft event-log-only. The herdr adapter is still the pre-binary stub (gap G3) — herdr 0.9.5 is now installed and its server runs. The pinned Flow diagram's contract — "This KanByte Agent owns delivery for this ticket", with rosters spawned "when a stage ticket begins execution" (agent-integration R2) — is unfulfilled: pressing Go on a Tasks card advances state but starts no agent.

## What Changes

- Wire the Go trigger (`POST /api/tickets/{ref}/go`, board-ui R3) to live agent spawn: after `start_execution` succeeds, kanbyte archives the previous stage's sub-agents (R4), creates the ticket's owning OpenCode session, accepts the ticket (owning `AgentRun` + herdr tab, R1), spawns the stage's roster via `spawn_roster` (R2/R3), and delivers the stage's latest versioned prompt to the owning session with a connection header (API base + seed token) so the agent can work the ticket through the API.
- Implement the real herdr adapter in `src/infra/herdr` (closes gap G3) behind the existing `Herdr` domain trait: tab create/close through the herdr CLI with a `u64`↔herdr-tab-id registry, `archive_session` = close the session's tabs, fail-soft (warn + no-op) when herdr is unreachable so the app stays runnable without it (design decision 7).
- Add the `AgentSpawnFailed` event kind (additive) and make spawn fail-soft: adapter failures never fail the Go request — the ticket still goes In-progress with its trigger event, and the failure is audited on the ticket History.
- Gate live spawn behind `KANBYTE_LIVE_SPAWN` (default off — tests stay hermetic and real-session cost is explicit) with config for the OpenCode endpoint/password, high-thinking availability (`KANBYTE_HIGH_THINKING`), and the prompt connection header's API base (`KANBYTE_API_BASE`).
- No UI changes: Go already exists on Tasks/Review/Test cards; spawn happens server-side inside the shared endpoint, so the UI and Overseer API paths stay identical (design decision 9 parity holds).

Out of scope (documented follow-ups): agent-side roster spawn (the seeded prompts tell the owning agent to spawn its roster, but no sub-agent-creation endpoint exists — app-side `spawn_roster` against the real driver is the implementation of record); the `ExecuteTasks` mid-ticket roster context (the lane-4 execution contract runs under owning-agent coordination within the Tasks ticket's In-progress phase); per-run scoped-token minting (the connection header uses the env seed token); herdr workspace/session creation (tabs live in herdr's default workspace); Docker/H-phase items.

## Impact

- Affected specs: `agent-integration` (new live-spawn requirement). Stacked on `add-kanbyte-foundation` (its agent-integration spec is the base; main specs are not yet promoted).
- Affected code: `src/domain/event_log.rs`, `src/infra/sqlite/mapping.rs`, `src/infra/herdr/mod.rs`, `src/config/services.rs`, new `src/application/live_spawn.rs`, `src/http/handlers/pipeline.rs` (`go`), tests.
- Runtime: `.env` (gitignored) gains `OPENCODE_API_URL`, `OPENCODE_PASSWORD`, `KANBYTE_SEED_TOKEN`, `KANBYTE_LIVE_SPAWN=true`; `.env.example` documents them.
- Docs: `docs/AGENT_API.md` (Go's new spawn behavior + `AgentSpawnFailed`), `GLOSSARY.md` if a term is introduced.