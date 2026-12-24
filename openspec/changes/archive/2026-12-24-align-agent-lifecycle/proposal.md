# Proposal

## Why

The owner asked: **"Are agents closed as designed?"** — after directing that Flow.drawio's agent open/close semantics be checked against the implementation, and stating the expected model: a brief-linked agent created at brief creation that exists for the ticket's lifetime; per-stage agents spawned into their correct herdr group; everything (ticket agent included) closed when the Done ticket is created; every closed agent session removed from tab/group/opencode so the user is not overwhelmed.

## Audit — the flow diagram vs the implementation (verified against code, 2026-12-22)

**What the flow diagram defines** (Flow.drawio, per-stage KanByte-agent panels): the KanByte agent is started at brief time and "owns delivery for this ticket" through every stage ("the original unique reference created at the brief stage will persist across the entire life of the ticket"); at brief generation BRIEF-REVIEWER is auto-spawned ("just after this KanByte Agent") and iterates until sign-off; at each stage trigger the previous stage's roster is archived with its herdr tab closed and the next roster spun up (BRIEF-REVIEWER → SPEC-WRITER/REVIEWER → TASK-BUILDER/REVIEWER → TASK-EXECUTOR pair → REVIEWER pair → TEST pair); at Done the KanByte agent creates the Done ticket and the Test ticket closes.

**What the implementation does today** (live_spawn.rs, agent_integration.rs, pipeline.rs):

| Lifecycle event | Diagram/owner expects | Implementation | Verdict |
|---|---|---|---|
| Previous-stage sub-agents at each stage Go | archived + tab closed | `archive_previous_stage`: tab closed + handle cleared + OpenCode soft-archived, fail-soft/idempotent | ✓ as designed |
| Owning session at Done | closed | chain close soft-archives every chain owning run (OpenCode side only) | ✓ (OpenCode side) |
| OpenCode closure semantics | removed | soft archive via documented OpenAPI, never hard delete | ✓ by design |
| **Lifetime ticket agent at brief** | created at brief creation, lives to Done | owning sessions created at GO per stage ticket (Tasks/Review/Test only); nothing at brief time; several can be alive at once | ✗ gap |
| **Brief/Spec stage rosters** | BRIEF-REVIEWER at brief; SPEC-WRITER/REVIEWER at spec | `roster_key_for` maps only Tasks/Review/Test — Brief/Spec (and the ExecuteTasks key) never spawn, though the domain vocabulary (`RosterKey` ×6, 11 roles) exists | ✗ gap |
| **Final-stage roster at Done** | closed | TEST-* roster spawns at test Go; Done has no Go; chain close touches owning runs only — TEST-* tabs + sessions survive forever | ✗ gap |
| **Owning agent's herdr tab at Done** | closed ("removed from tab") | chain close carries NO herdr port — the owning tab survives the session archive (test-documented: "the owning agent's tab survives") | ✗ gap |
| **Workspace at Done** | cleaned up ("removed from ... group") | add-herdr-ticket-workspaces: kanbyte NEVER closes workspaces | ✗ conflicts with the owner's cleanup direction |
| **Stage prompts target** | the persistent owning agent ("the Create Spec button ... generates a prompt in the KanByte agent that owns delivery") | each Go creates a fresh owning session and prompts that | ✗ consequence of the lifetime gap |

**Verdict: stage-to-stage agent closure IS as designed (✓ rows). The lifetime model is not: there is no brief-time agent, Brief/Spec rosters never spawn, and Done leaves the owning tab, the final roster, and the workspaces behind.**

## What Changes

- **Lifetime ticket agent**: brief creation spawns the ticket's owning agent (OpenCode session + herdr tab in the brief ticket's workspace + owning AgentRun) — gated by `live_spawn` (cost stays explicit, off by default), fail-soft, idempotent. The run survives every stage transition (never archived at a stage trigger; only at chain close). Stage triggers (green light, create spec, create tasks, Go) deliver the versioned stage prompt to the LIFETIME agent — it "manages things until the task is done". Per-stage owning sessions are retired (Go no longer mints a fresh owning session; a chain missing one — pre-change or gate-off history — lazily gets one, fail-soft).
- **Per-stage rosters at every stage**: the spawn wiring extends to the stages the diagram defines (brief → BRIEF-REVIEWER; spec trigger → SPEC-WRITER/REVIEWER; tasks authoring → TASK-BUILDER/REVIEWER; execute → TASK-EXECUTOR pair; review → REVIEWER pair; test → TEST pair), each roster landing in the correct herdr group (the stage ticket's workspace — the landed per-ticket labeling stands). The domain roster vocabulary already exists; this is wiring, not new vocabulary.
- **Done closes everything**: when the Done ticket is born, chain close extends to (a) the lifetime owning agent's herdr tab (closed + handle cleared — not just the OpenCode archive), (b) EVERY live stage roster in the chain (TEST-* included: tab closed + session archived — the existing per-sub-agent archival mechanism, applied chain-wide), (c) the chain's herdr workspaces (closed after the tabs are gone — SUPERSEDES add-herdr-ticket-workspaces' never-close requirement; an empty workspace is clutter, the ticket's history lives in kanbyte). Fail-soft + idempotent throughout.
- **Closure cleanup semantics fixed**: every closed agent session is removed from herdr (tab closed) AND opencode (soft-archived, never hard-deleted); the group is removed at chain end. "Removed from tab/group/opencode" is the owner's stated bar.

Out of scope: hard-deleting OpenCode sessions (soft archive is the documented closure); the rework-loop choreography beyond what stage triggers already do; new endpoints/scopes (the lifetime spawn rides brief creation; chain close rides test-outcome — both existing); prompt CONTENT redesign (the versioned stage prompts stand; only the delivery TARGET changes); the board UI (no new controls).

## Impact

- Affected specs: `agent-integration` (ADDED: lifetime agent, all-stage rosters, Done full closure, workspace cleanup — the workspace requirement explicitly supersedes add-herdr-ticket-workspaces' lifecycle requirement; the owning-session requirement supersedes add-live-agent-spawn's per-Go owning session). Stacked on `add-kanbyte-foundation`, `add-live-agent-spawn`, `add-agent-lifecycle-archive`, `add-herdr-ticket-workspaces`, `add-agent-registry`.
- Affected code (trait-first where touched): `live_spawn.rs` (brief-time spawn, Go retarget, chain-close extension with the herdr port), `agent_integration.rs` (lifetime resolution, chain-wide roster archival), `pipeline.rs` handlers (trigger points), roster wiring (`roster_key_for` + trigger mapping). NO new endpoints/scopes/event kinds (existing spawn/audit events carry the lifetime agent; reuse). GLOSSARY add-only. Parity matrix untouched (no route delta). Additive commits only; kanbyte contains NO LLM logic.