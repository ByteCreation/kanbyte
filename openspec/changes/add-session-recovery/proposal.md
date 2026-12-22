# Proposal

## Why

The owner's request: **if an OpenCode session is closed in herdr and the ticket is not yet complete, there must be a way to reconnect the session with the ticket if it is still available, or to start a new session and reconnect it with the ticket** — managed from a **spaceship/launch icon menu** that also offers **model/endpoint choices**. "Make sure things are recoverable."

## What's in place already (verified against code + the live OpenAPI, 2026-12-22)

- **Session ids are persisted**: every `AgentRun` carries `opencode_session_id`, a `herdr_tab` handle (attach/clear), status (`Active/Paused/Stalled/Completed`), session name, role, ticket reference — the pairing record exists.
- **Automatic stall recovery exists but is tab-blind**: the supervisor's `create_regenerated_run` (agent_supervisor.rs:617) mints a fresh session ("(regenerated)" title) + a ticket-history prompt + a new run record — **no herdr tab** (the known gap the owner flagged earlier: "regenerated runs currently get NO herdr tab at all"). Triggered automatically by heartbeat/stall detection (`StallDetected`/`StallRecoveryAttempted` events + the recovery ledger) — NOT user-initiatable.
- **The reconnect mechanism exists but is unwired**: `open_tab_in_workspace` + `agent start --session` bind a tab to an existing OpenCode session (landed with add-herdr-ticket-workspaces); `ensure_workspace` resolves the ticket's group. Nothing calls these for recovery.
- **Session availability is detectable**: the OpenCode server documents `GET /api/session/{sessionID}` (re-verified against the live OpenAPI) — but `SessionDriver` (domain/opencode.rs:72: create/rename/prompt/archive) has NO availability check.
- **Model choices exist**: the pin chain (assigned agent's registry pin → `agent.default_assigned` pin → global `opencode_model` → server default — add-agent-registry D3) + the registry's per-agent pins. **Endpoint is single**: one global `opencode_api_url` (single-node design — add-agent-registry D4's pushback precedent).
- **No launch icon exists**: the frontend has no rocket/spaceship icon (icons.tsx: Check/Pencil/Pause/Clock/Agent/Plus/Triangle/X/Warning/Sun/Moon/Gear); the "Go" stage button is a text ActionButton (a stage TRIGGER, not a management surface). The launch icon is NEW.

## Gaps this change closes

1. No user-initiated recovery: a session closed in herdr (or otherwise detached) on an incomplete ticket has no reconnect/restart path.
2. No session-availability detection (SessionDriver lacks it).
3. Regenerated (stall-recovered) runs get no herdr tab — automatic recovery is invisible in herdr.
4. No model/endpoint choice surface at recovery time.

## What Changes

- **Session availability detection**: `SessionDriver` gains `session_available(session_id)` (GET `/api/session/{id}` — exists + not archived), trait-first.
- **Two parity endpoints** (tickets:write): `POST /api/tickets/{ref}/reconnect-session` (restore the run's herdr tab bound to its still-available session in the ticket's workspace; idempotent no-op when already bound; 409 on Done or unavailable session) and `POST /api/tickets/{ref}/restart-session` (fresh session on the chosen model or the pin chain + re-pairing as a new run record carrying the ticket history — the regeneration pattern — + herdr tab restoration; 409 Done; 422 bad model; fail-soft herdr).
- **One additive event kind** `session_recovered` (`{action: reconnected|restarted, run_id, session_id?, model?}`) on the ticket History — mapping.rs both directions + round-trip.
- **Launch menu (board-ui)**: a new RocketIcon (launch) control on actionable cards' footer row (Done: none — R7) opens the session-management menu — the ticket's runs (owning first) with status/session-name/tab/availability, per-run **Reconnect** / **Start new session**, a **model choice** for restart (registry pins + global default), and the current endpoint **read-only**.
- **Automatic-recovery parity**: regenerated runs restore their herdr tab (fail-soft) — automatic recovery becomes as visible/recoverable as manual.

**Pushback (endpoint)**: per-session endpoint choice = multi-node routing — a different architecture (add-agent-registry D4 precedent). The menu shows the single global `opencode_api_url` read-only; per-session endpoints are a follow-up if ever needed. Model choice is in scope (the pin chain already models per-session pins).

Out of scope: per-session endpoints (above); hard-deleting sessions (soft archive stands); pause/resume semantics (existing paths); roster-template changes; the Go stage trigger (stays a stage trigger — the launch menu is separate).

## Impact

- Affected specs: `agent-integration` (ADDED: availability, reconnect, restart, automatic parity), `board-ui` (ADDED: launch menu control). Stacked on `add-kanbyte-foundation`, `add-live-agent-spawn`, `add-agent-registry`, `add-herdr-ticket-workspaces`, `add-session-naming` (restarted sessions reuse the run's session name — the naming change governs its shape), `align-agent-lifecycle` (lifetime agent = the usual reconnect target).
- Affected code (trait-first): `SessionDriver` + adapter (`session_available`), `agent_supervisor.rs` (tab restoration), recovery service + routes/handlers (2 routes — **E-gate coverage test updates: route delta**), board payload run summaries, `TicketCard.tsx` + a new menu component, RocketIcon. Parity matrix rows + dual-path legs + AGENT_API + click-through + GLOSSARY add-only in-change. **Sequencing**: overlaps the queued `align-agent-lifecycle` + `add-session-naming` (supervisor/live-spawn/domain code) and landed `fix-board-control-gaps` (TicketCard footer) — the builder works out parallel vs queue; queueing behind the current queue is the safe default. Additive commits only; kanbyte contains NO LLM logic.