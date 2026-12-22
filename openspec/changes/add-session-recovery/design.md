# Design

## D1 — session availability detection (trait-first)

`SessionDriver` (domain/opencode.rs) gains `session_available(session_id) -> bool`: GET `/api/session/{id}` (documented OpenAPI, re-verified live) — available = the session exists AND is not archived (the soft-archive state kanbyte's own closures produce; the adapter maps the documented session shape). Trait tests first (fake driver); real adapter + shim tests (200-not-archived → true; 404 → false; archived → false; endpoint failure → false, fail-soft). This is the "if it is still available" check the owner's request names.

## D2 — two parity endpoints, tickets:write

`POST /api/tickets/{ref}/reconnect-session` and `POST /api/tickets/{ref}/restart-session`, both `{run_id?}` (default: the ticket's owning run — role `None`; 404 unknown ticket/run, run must belong to the ticket). Guards: 409 on Done (terminal — the `require_actionable` pattern); reconnect additionally 409 when the session is unavailable (the UI then offers Restart); restart 422 on a malformed model (`providerID/modelID` shape — the registry's pin validation). No new scopes (tickets:write stands). Routes + handlers + feature tests for every branch (403/404/409/422 + happy paths + idempotency).

## D3 — reconnect semantics

Reconnect restores the binding, it does not recreate anything: the run's `opencode_session_id` is checked available (D1); the herdr tab is (re)opened in the ticket's workspace (`ensure_workspace` + `open_tab_in_workspace` + `agent start --session` — the landed binding mechanism) and attached to the run (`attach_herdr_tab`; a stale handle is cleared first). NO new prompt — a reconnected session keeps its context (that is the point of reconnecting). Idempotent: already bound + available → success no-op, no duplicate event. One `session_recovered` event `{action: "reconnected", run_id, session_id}`. Herdr failure → fail-soft (the re-pair/verification stands; warned — the run's session binding is the durable part).

## D4 — restart semantics

Restart recreates the session and re-pairs it: a fresh OpenCode session on the chosen model (body `{model?}` — else the pin chain: assigned agent's registry pin → `agent.default_assigned` pin → global → server default) + the regeneration pattern — a NEW run record (same ticket reference + role, the run's existing session name) prompted with the ticket history (the supervisor's `regeneration_prompt` pattern — the pairing record carries the work forward) + herdr tab restoration in the ticket's workspace. One `session_recovered` event `{action: "restarted", run_id, session_id, model?}`. Fail-soft: a herdr failure never fails the restart (the re-pairing stands; warned). The old run record stays (history; R7 idempotency — regeneration duplicates nothing but the run).

## D5 — automatic-recovery parity (the tab-blind gap closes)

`create_regenerated_run` (the stall path) gains the herdr tab restoration (same mechanism as D4's tab step) — the supervisor's recovery path takes the herdr port (plumbing: the service gains it like the Go path carries it). `StallDetected`/`StallRecoveryAttempted` events stand unchanged (the ledger is the audit); fail-soft (a herdr failure never fails the regeneration). After this change, automatic and manual recovery are equally visible in herdr — "make sure things are recoverable" covers both doors.

## D6 — the launch menu (board-ui)

A new **RocketIcon** (launch/spaceship — the frontend has none today; the "Go" stage button stays a stage trigger) renders in actionable cards' footer control row (`data-slot="card-footer-controls"`, grouped with the stage controls/Review/X); Done cards render none (R7 footer prohibition). It opens the session-management menu: the ticket's runs — **owning run first**, then live roster runs — each with status, session name, tab presence, and session availability; per-run **Reconnect** (enabled when the session is available) and **Start new session** (always); a **model choice** for restart (the registry's pins + the global default — the pin chain's sources); the current endpoint **read-only** (D7). The board payload carries per-card run summaries (id, session name, status, has_tab — single fetch, no N+1, the registry-icon-map pattern); availability is checked server-side at action time (reconnect 409 → the menu offers Restart). Writes reload (server is truth) + toast through the shared channel. The menu is keyboard-operable (real buttons, labels, `data-testid`s for e2e).

## D7 — endpoint pushback (single node)

The menu shows the single global `opencode_api_url` read-only. Per-session endpoint choice = multi-node routing — a different architecture (add-agent-registry D4's pushback precedent; kanbyte talks to one OpenCode server). Model choice IS in scope (the pin chain already models per-session pins; the registry supplies the choices). Per-session endpoints: a follow-up if ever needed. Flagged in the report.

## D8 — event, naming, sequencing

ONE additive event kind `session_recovered` (`{action, run_id, session_id?, model?}`) — mapping.rs both directions + round-trip tests; AGENT_API event-category row. Restarted sessions reuse the run's session NAME (regeneration pattern) — this name reuse is INTENTIONAL, and add-session-naming's uniqueness requirement ("no two live sessions share a name within a ticket") is SCOPED TO STAGE SPAWNS: same-name runs on a ticket after a restart are EXPECTED (the old session may still be alive — the herdr-closed-but-OpenCode-available case restart exists for); kanbyte looks runs up by id/ticket-ref/role, never by name; herdr labels are not keys; the FNV-1a suffix keeps live agent NAMES unique. With `add-session-naming` queued, the reused name is the new `{ref} {type} {identifier}` shape (this change is naming-agnostic: it reuses whatever `session_name` the run carries). Sequencing: this change overlaps `align-agent-lifecycle` + `add-session-naming` (supervisor/live-spawn/domain/agent.rs) and landed `fix-board-control-gaps` (TicketCard footer row) — the builder works out parallel vs queue (owner's instruction); queueing behind the current queue is the safe default. The lifetime agent (align-agent-lifecycle) is the usual reconnect target — the two changes compose (reconnect restores its tab; restart re-pairs it).