# Proposal

## Why

The user's direction: "openapi needs to be used to spawn agents as per the application design, connect this functionality with the app" — the whole agent lifecycle (spawn, prompt, heartbeat, archive/stop) must run through the OpenCode server's documented OpenAPI endpoints, with no CLI shortcuts for session operations.

Audit (re-verified against the live tree and the server's `/openapi.json`):

- **Wired**: `OpenCodeAdapter` (reqwest) drives `POST /api/session` (create), `PATCH /api/session/{id}` (rename), `POST /api/session/{id}/prompt` (stage-prompt delivery). Heartbeats flow agent→kanbyte (`POST /api/agent-runs/{id}/heartbeat`) — not OpenCode, not this gap.
- **THE GAP**: `SessionDriver::archive_session` — the soft archive via `PATCH /api/session/{id}` with `{"archived": true}` ("KanByte archives, never destroys") — is implemented in the adapter (`src/infra/opencode/mod.rs`) and declared in the domain trait, but has **ZERO application-layer callers** (a doc comment in `agent_integration.rs` says it "stays available"). The herdr side of archival IS wired (R4: `archive_previous_stage` closes tabs, stamps `sub_agents.archived_at`, logs `SubAgentArchived`), but the OpenCode session side is not connected. Live `/openapi.json` inspection confirms: no abort/stop endpoint for sessions exists (`/interrupt` stops the active RUN, `/background` moves it aside — neither terminates); soft archive via PATCH is the documented termination path; DELETE is a hard delete kanbyte never uses.
- Result: every agent session kanbyte ever spawns — sub-agents at stage advance, owning agents at chain close — is left live on the OpenCode server forever. The lifecycle's archive half is unbuilt by construction.

## What Changes

- **Previous-stage archival, OpenCode side**: `archive_previous_stage` (R4) additionally soft-archives each archived sub-agent's OpenCode session (from `agent_runs.opencode_session_id`) alongside the herdr close — idempotent (already-archived → skip, mirroring the herdr side) and fail-soft (archive failure never fails the committed stage start; `tracing::warn`; the existing `SubAgentArchived` event stands as the audit).
- **Terminal archival at chain close**: when the chain closes — the single transition where the Done ticket is born terminal and its predecessor closes (`record_test_outcome` Advance in `pipeline.rs`) — the OpenCode sessions of the owning agent runs recorded for the chain's executed tickets are soft-archived. **Revision to the brief's phrasing, flagged for reconciliation**: the brief says "the OWNING agent's session" (singular); each stage ticket's Go creates its OWN owning session, and R4 explicitly preserves predecessor owning agents through stage advance — so a completed chain would leak every stage's owning session. The spec archives ALL owning sessions recorded for the chain's executed tickets (Tasks/Review/Test as applicable), not just the last.
- **Audit**: ONE additive `EventKind` — `owning_session_archived` (mapping.rs both directions) — recorded on the History of each ticket whose owning session was archived at chain close. Previous-stage sub-agent archival reuses the existing `SubAgentArchived` event (same archival act, no new kind).
- **Trait boundary unchanged**: `SessionDriver::archive_session` already exists in the domain trait — no new trait method (trait-first rule: the audit proved none needed); the application service calls the driver trait; the adapter implements the trait only.
- **Documented-OpenAPI-only rule made explicit**: session lifecycle operations (create/rename/prompt/archive) go through the OpenCode server's documented OpenAPI endpoints; NO CLI shortcuts for OpenCode session operations. herdr CLI calls (tab create/close/list) remain tab/UI operations per the landed design — out of scope. DELETE (hard delete) is never used.

**No new HTTP surface**: this is internal wiring of existing transitions — NO parity-matrix rows, NO dual-path legs, NO `AGENT_API.md` change (nothing agent-facing changes; agents never archive sessions through kanbyte).

Out of scope: herdr tab operations (landed design); heartbeats (agent→kanbyte channel); sessions of chains that end in rework or brief-restart rather than Done (their owning sessions live on until the chain eventually closes or Done — a follow-up if the user wants it); the `/interrupt` run-stop operation (not a lifecycle termination); secrets/portability (unchanged — no new config); kanbyte contains NO LLM logic (orchestration only); additive commits only.

## Impact

- Affected specs: `agent-integration` (ADDED requirements only — base specs unpromoted, so MODIFIED is not a valid openspec move; see design D8 for the stacking decision vs extending the still-open-but-task-complete `add-live-agent-spawn`).
- Affected code: `src/application/agent_integration.rs` (previous-stage wiring), `src/application/pipeline.rs` (terminal wiring at the single Done transition), `src/infra/sqlite/mapping.rs` (+ `domain` EventKind) for the additive variant; tests via the existing in-memory `SessionDriver` fake (no new fake needed). No routes, no handlers, no UI, no docs beyond GLOSSARY add-only.