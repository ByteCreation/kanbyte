# Proposal

## Why

The full-flow e2e suite (`add-e2e-flow-suite`) surfaced five app-vs-design divergences, documented (not patched, per the escalation rule) in `docs/E2E_FLOW_TEST_PLAN.md` §11. A code-traced investigation of all five (file:line, design docs, the harness) reached a verdict: **two are genuine gaps to fix, three are intentional behaviors to formally accept.** This change closes all five — the two fixes land in `src/` (with the e2e suite updated to assert the corrected behavior and the two-run proof re-run), the three accepts are recorded as decisions.

The divergences and verdicts:

1. **`stage_action_refused` logged ×2, not ×4** — the gate and precondition refusals audit an event, but the two payload-driven rework-without-findings refusals (review-outcome, test-outcome) return a bare 422 with no event. The event's documented purpose is to audit *attempted* refused stage actions; a rework outcome is one. **FIX** (~6 lines — `create_rework_ticket` already has `self.events` + `source.reference()` in scope, and both branches funnel through it).
2. **The ExecuteTasks roster is skipped on a created Tasks ticket** — the L4 spawn guard keys on "the ticket has ANY run," which is always true after create-tasks minted the authoring pair, so the first legitimate `go` on a Tasks ticket never spawns the execute (TASK-EXECUTOR) roster. This contradicts the code's own Tasks→ExecuteTasks mapping (`live_spawn.rs:849-856`) and the `align-agent-lifecycle` requirement ("execute → TASK-EXECUTOR pair"). **FIX** — the guard must be roster-context-aware, and the same-ticket roster swap must archive the outgoing pair.
3. **The owning agent logs `sub_agent_renamed`, not `sub_agent_spawned`** — **ACCEPT**: the lifetime owning agent is not a sub-agent (role `None`, unparented top-level session); logging `sub_agent_spawned` for it would mislabel it and break the phase-7 invariant (`sub_agent_spawned` count == parented shim creates). The rename is the acceptance audit; the decision is pinned in `agent_integration.rs` module docs.
4. **The artifact current-version endpoint 404s until an append** — **ACCEPT**: with zero versions there is no "current" representation to return; 404 is the RESTful answer, and `GET …/artifact/versions` (200 + list) already answers existence. Seeding a contentless v1 would pollute the immutable append-only log.
5. **`herdr_bin` whitespace refuses with the framework message** — **ACCEPT**: the framework `required` rule (blank = trim+empty) is the uniform first gate on the shared `value` field across all 10 enterable keys; both outcomes are 422 with clear messages, and the domain rule remains a tested invariant. Unifying the message would touch the shared validation contract for a cosmetic gain.

## What Changes

- **Fix 1 — refusal-audit completeness**: `create_rework_ticket` records `stage_action_refused` before its 422 (covers both the review and test branches at the single choke point). The e2e suite's phase-7 assertion reconciles ×2 → ×4.
- **Fix 2 — roster-context spawn idempotency**: the L4 guard skips only when the *target roster's* roles already have runs on the ticket (not "any run"); a `go` on an authored Tasks ticket spawns the ExecuteTasks pair and archives the authoring pair as the roster swap. The e2e suite asserts the spawn + swap archival (replacing the current skip assertion).
- **Accepts 3/4/5**: recorded as decisions in design D3 — no code change (divergence 4's 404 message is noted as an optional trivial accuracy tweak, not required).
- **e2e suite re-verified**: the two-run hermetic proof re-runs against the corrected app (the suite is the gate; its assertions change with the app).

Out of scope: divergence 3's optional `OwningAgentAccepted` event kind (the current rename is correct + invariant-preserving); divergence 4's 404 message reword (optional, non-behavioral); any LLM logic (kanbyte stays orchestration-only).

## Impact

- Affected specs: `pipeline-orchestration` (ADDED: every stage-action refusal is audit-logged), `agent-integration` (ADDED: roster spawns are idempotent per roster context + same-ticket roster-swap archival). ADDED-only stacking (base specs unpromoted, so MODIFIED is not a valid move).
- Affected code: `src/application/pipeline.rs` (Fix 1 — event before the rework 422); `src/application/live_spawn.rs` (Fix 2 — roster-context guard) + `src/application/agent_integration.rs` (Fix 2 — same-ticket roster-swap archival); `e2e/full-flow/harness.mjs` + `openspec/changes/add-e2e-flow-suite/design.md` (assertions reconciled to the corrected app); `docs/E2E_FLOW_TEST_PLAN.md` §11 (the five divergences marked RESOLVED). Additive commits only.
- kanbyte contains NO LLM logic — these are control-flow / audit / spawn-guard changes.