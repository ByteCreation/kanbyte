# Tasks

## 1. Domain layer (trait-first — decision 13)

- [x] 1.1 `src/domain/herdr.rs`: the `Herdr` trait gains `close_workspace(workspace)` (the chain-close cleanup needs it; ensure_workspace/open_tab_in_workspace/archive_session/close_tab stand) — trait tests: close recorded, object-safety preserved
- [x] 1.2 `src/infra/herdr/mod.rs`: `close_workspace` implementation (`herdr workspace close <id>`; label-resolved id or cached id; fail-soft — a failed close is warned, never propagated) + shim tests (close by id, lookup-miss degradation)

## 2. Lifetime ticket agent (`live_spawn.rs` + `agent_integration.rs`)

- [x] 2.1 Brief-creation spawn: `create_brief` (existing endpoint path) gains the gated, fail-soft, idempotent-per-chain spawn step — lifetime owning session + tab in the brief ticket's workspace + owning run on the CHAIN ROOT reference + accept-path events; gate off = state machine only (today's behavior)
- [x] 2.2 Go retarget: `spawn_for_stage_with` resolves the chain's lifetime run (no fresh owning session per stage); missing → lazily ensure one (same gated/fail-soft path); idempotency guard moves per-ticket → per-chain; stage-prompt header carries the lifetime run's id
- [x] 2.3 Stage triggers prompt the lifetime agent: green light / create spec / create tasks / Go deliver the versioned stage prompt to the lifetime session (outcomes stay agent-initiated); feature tests for each trigger + the lazy-ensure path + old-chain compatibility (per-stage runs still archived at chain close)

## 3. All-stage rosters (`roster_key_for` wiring)

- [x] 3.1 Extend the spawn wiring to the diagram's per-stage mapping (brief → BRIEF-REVIEWER; spec → SPEC-WRITER/REVIEWER; tasks authoring → TASK-BUILDER/REVIEWER; execute → TASK-EXECUTOR pair; review → REVIEWER pair; test → TEST pair) — reconcile stage→RosterKey with the diagram panels (the ExecuteTasks key's trigger point included); roster tabs land in the stage ticket's workspace (ensure_workspace per ref)
- [x] 3.2 Previous-stage archival extends naturally via the chain graph (no mechanism change — more stages feed `archive_previous_stage`); feature tests: spec trigger swaps BRIEF-REVIEWER → SPEC-*; each stage's roster spawns in its own workspace

## 4. Done full closure (`live_spawn.rs` chain close + `pipeline.rs` handler)

- [x] 4.1 Chain close gains the herdr port and extends, in order: (a) every live stage roster chain-wide (tab closed + handle cleared + session soft-archived — TEST-* included), (b) the lifetime owning agent (tab closed + handle cleared + session archived — the owning-tab gap), (c) the chain's workspaces closed AFTER the tabs are gone (label-resolved per chain refs); fail-soft per item, idempotent (Completed/closed skipped). REVIEWER NOTE: keep the R4 test green (agent_integration.rs "the owning agent's tab survives stage advance") — the lifetime agent must survive EVERY stage transition (spec scenario); stage-advance survival and Done closure are different points; only chain close gains the herdr port
- [x] 4.2 `test_outcome` handler passes the herdr port to chain close; feature tests: Done closes roster + owning tab + sessions + workspaces; a non-Done ticket's workspace untouched; retried chain close skips completed work; fail-soft legs (herdr absent → OpenCode archive still attempted)

## 5. Docs + gates

- [x] 5.1 `docs/AGENT_API.md`: brief-creation + Done-closure behavioral notes (lifetime agent; full chain cleanup at Done); `GLOSSARY.md` ADD-ONLY (lifetime ticket agent; chain-close cleanup — existing entries untouched). REVIEWER CROSS-CHANGE NOTE: the new "chain-close cleanup" glossary entry must carry a SUPERSESSION NOTE for the "Ticket workspace" entry's Done claim ("KanByte NEVER closes a workspace — including at Done") — the same add-only supersession shape add-session-naming uses for "Naming convention" (this change supersedes that Done claim, scoped to Done)
- [x] 5.2 Confirm no API delta: parity matrix + E-gate coverage untouched (no route delta); flow diagram untouched (code aligns TO it); `openspec validate --all --strict` green

## 6. Close-out

- [x] 6.1 Done-checklist vs the flow diagram's per-stage panels: lifetime agent at brief; every stage's roster in its group; previous-stage closure at each trigger; Done closes roster + owning agent + workspaces; full `cargo test` green; additive commit; report at each phase gate per §8 mechanics. REVIEWER NOTES for the gate report: (a) the old live-spawn scenario "Go spawns the owning agent and roster" becomes PARTIALLY STALE after supersession (owning-agent portion superseded; roster/archival/prompt-delivery portions remain) — flag it so the supersession is auditable; (b) record the chosen stage→RosterKey mapping (incl. the ExecuteTasks key's trigger point — builder's discretion per D2) in the report