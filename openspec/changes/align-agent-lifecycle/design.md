# Design

## D1 — the lifetime ticket agent

Brief creation (`create_brief`, the existing parity endpoint — no new surface) gains a gated, fail-soft, idempotent spawn step: resolve `live_spawn`; if on, ensure the chain's owning agent — OpenCode session (`{root_ref} KanByte agent`), herdr tab inside the brief ticket's workspace (the landed per-ticket labeling; `ensure_workspace` + `open_tab_in_workspace` as today), owning `AgentRun` (role `None`) on the ROOT ticket's reference, accept-path events (rename/`SubAgentRenamed`) as today. The run's ticket reference is the chain root — chain close's per-ticket `role.is_none()` lookup finds it wherever it sits (old chains keep their per-stage runs and archive them exactly as today — backward compatible, no migration).

**Stage triggers prompt the lifetime agent**: green light (brief actions — "it's over to the agent to generate KanByte actions"), create spec, create tasks, and Go deliver the versioned stage prompt (existing `stage_prompts`, header carries the LIFETIME run's id for heartbeat guidance) to the lifetime session via `send_prompt`. Outcomes (execution-complete/review-outcome/test-outcome) stay agent-initiated API calls — no prompt needed.

**Go retarget**: `spawn_for_stage_with` no longer creates a fresh owning session per stage ticket. It resolves the chain's lifetime run (root reference); missing (pre-change chains, gate-off history) → lazily ensure one (same gated/fail-soft path), then archive the predecessor's sub-agents (unchanged), spawn the stage roster (D2), and prompt the lifetime session. The `KANBYTE_LIVE_SPAWN` gate and the fail-soft contract (`agent_spawn_failed` audit, never fails the committed transition) are unchanged — the gate now also covers brief-time spawn (cost stays explicit; off = state machine only, exactly today's behavior).

**Supersession**: add-live-agent-spawn's "creates the ticket's owning OpenCode session [per Go]" is superseded — one owning agent per CHAIN, created at brief time (or lazily), not per stage ticket. The idempotency guard moves from per-ticket (`runs.for_ticket(ticket_ref)`) to per-chain (a chain with a lifetime run never re-mints one).

## D2 — per-stage rosters at every stage, in the correct group

The domain vocabulary is complete (`RosterKey` ×6 — Brief/Spec/Tasks/ExecuteTasks/ExecuteReview/ExecuteTest; 11 `SubAgentRole`s) but `roster_key_for` maps only Tasks/Review/Test. The wiring extends to the flow diagram's per-stage mapping: brief stage → BRIEF-REVIEWER (auto-review at brief generation — spawned alongside the lifetime agent, iterating until sign-off per the diagram); spec trigger → SPEC-WRITER + SPEC-REVIEWER; tasks authoring → TASK-BUILDER + TASK-REVIEWER; execute → TASK-EXECUTOR pair; review → REVIEWER pair; test → TEST pair. Exact stage→key mapping (including the unused ExecuteTasks key's trigger point) is the builder's to reconcile with the diagram's panels — the requirement fixes the diagram's mapping, not the code's key names. Every roster tab lands in the stage ticket's workspace ("its correct group" — the landed per-ticket labeling stands; `ensure_workspace` per ticket ref). Existing per-stage closure (`archive_previous_stage` — predecessor's live sub-agents: tab closed + handle cleared + OpenCode soft-archived) extends naturally to the new stages via the chain graph — no mechanism change, just more stages feeding it.

## D3 — Done closes everything (chain-close extension)

When the Done ticket is born (`test_outcome` → Done), chain close extends from "owning sessions on the OpenCode side" to full cleanup, in order:

1. **Every live stage roster in the chain** (TEST-* included — the current gap): for each ticket in the chain, each live sub-agent → herdr tab closed + handle cleared + OpenCode session soft-archived (the existing per-sub-agent archival mechanism, applied chain-wide instead of only at stage Go).
2. **The lifetime owning agent**: OpenCode session soft-archived (as today) AND its herdr tab closed + handle cleared (the gap: chain close carries no herdr port today — it gains one).
3. **The chain's herdr workspaces**: closed AFTER the tabs are gone (label-resolved per the chain's ticket refs — `workspace list` match, `workspace close`).

Fail-soft per item (warned, the rest still attempted — the Done transition's own events are the record), idempotent (Completed runs skipped; closed tabs/workspaces skipped), gated by nothing new (chain close already runs on Done regardless of the spawn gate — cleanup of what exists). **Supersession**: add-herdr-ticket-workspaces' "KanByte SHALL NOT close a ticket's workspace — at Done or otherwise" is superseded at DONE: an empty workspace is clutter; the ticket's record lives in kanbyte (History/events), not in an empty herdr group. The workspace stays open for every non-Done ticket (the landed requirement's intent — organization DURING the ticket's life — is untouched).

## D4 — closure cleanup semantics (the owner's bar)

"Each time an agent session is closed it has to be removed from tab/group/opencode": herdr tab closed (+ run handle cleared) AND OpenCode session soft-archived (never hard-deleted — the documented closure semantics stand; a soft-archived session is removed from the agent's working surface) — per agent, at every closure point (stage transitions for rosters; Done for everything remaining). The GROUP (workspace) is removed at chain end only (D3.3) — mid-ticket, workspaces stay open as the organization surface.

## D5 — compatibility + gates

Old chains (per-stage owning runs, spawned pre-change): chain close archives their runs exactly as today (the per-ticket lookup finds them); their tabs — the extension in D3.2 also closes surviving owning tabs chain-wide, so old chains benefit too. Gate-off history: briefs created while `live_spawn` is off have no lifetime agent; the first gated Go lazily ensures one (D1) — fail-soft. No migration, no new config keys (the gate + `HERDR_BIN` + endpoint settings all stand). The `live_spawn` gate's stated rationale (spawned agents are real LLM work; cost stays explicit) covers brief-time spawn identically.

## D6 — no API surface delta; docs

No new endpoints/scopes/event kinds: the lifetime spawn rides brief creation (existing `POST /api/tickets` path), chain close rides `test-outcome` (existing), stage prompts ride the existing delivery. Existing spawn/accept events (`SubAgentRenamed`, `SubAgentSpawned`, `agent_spawn_failed`) carry the lifetime agent — reuse, no new audit vocabulary. Parity matrix + E-gate coverage untouched (no route delta). AGENT_API.md: the brief-creation + Done-closure behavioral notes update (agent-facing docs with behavior changes). GLOSSARY add-only: lifetime ticket agent; chain-close cleanup. Flow diagram: UNTOUCHED — this change ALIGNS code to it (the diagram's Done panel implies roster cleanup via "the Test ticket can be closed"; the owner's directive makes the full closure explicit — no diagram edit needed).