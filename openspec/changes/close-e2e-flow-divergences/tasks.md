# Tasks

## 1. Fix 1 — refusal-audit completeness (`src/application/pipeline.rs`)

- [x] 1.1 In `create_rework_ticket` (~line 537-542), record `StageActionRefused` on the source ticket before the `abort_with(422, …)` — detail naming the reason ("rework requires at least one finding todo"). `self.events` + `source.reference()` are already in scope (used at 586-605). This single choke point covers both the review-outcome and test-outcome branches → the exercised vocabulary reaches ×4. No new EventKind (reuses `stage_action_refused`).
- [x] 1.2 Unit tests (extend the existing pipeline refusal tests): a review-outcome rework with no findings logs `stage_action_refused` + 422; a test-outcome rework with no findings does likewise; state unchanged.

## 2. Fix 2 — roster-context spawn idempotency (`src/application/live_spawn.rs` + `agent_integration.rs`)

- [x] 2.1 Refine the L4 guard in `try_spawn` (~line 179-186): skip only when the TARGET roster's roles already have runs on the ticket, not when the ticket has any run. **`try_spawn` does not currently load the ticket before the guard** — resolve the target roster first: load the ticket → its stage → `roster_key_for(stage)` (`live_spawn.rs:849-856`; Tasks→ExecuteTasks) → the roster's roles, then filter `for_ticket(ticket)` runs by those roles (`AgentRun.role`). Skip only if the target roster's roles already have runs. A retried `go` for the same roster stays a no-op (retry idempotency); a `go` for a different roster context (ExecuteTasks on an authored Tasks ticket) spawns.
- [x] 2.2 Add same-ticket roster-swap archival: when the ExecuteTasks roster spawns on a ticket already carrying the authoring pair (TASK-BUILDER/REVIEWER), archive the authoring pair (herdr tab closed + OpenCode session soft-archived, `SubAgentArchived` event) as the execute roster lands — the intra-ticket analogue of R4's predecessor archival (`agent_integration.rs:306-323`). Fail-soft + idempotent per item. No new EventKind (reuses `SubAgentArchived`).
- [x] 2.3 Unit tests: `go` on an authored Tasks ticket spawns the ExecuteTasks pair (the guard does not skip on the authoring runs) + the authoring pair archives (roster-swap); a retried `go` for the same roster spawns nothing (retry idempotency); the rework-ticket path (KB-5/KB-8 analogue) still spawns the ExecuteTasks roster as before.

## 3. e2e suite reconciliation + re-verification (the suite is the gate)

- [x] 3.1 `e2e/full-flow/harness.mjs`: the phase-7 refusal assertion (~line 1082) reconciles ×2 → ×4; remove the bare-422 D8 note (~line 716); the KB-3 roster assertion (~lines 617-631) replaces the `goSpawnSkipped` check with "the ExecuteTasks roster SPAWNS on Go(KB-3) + the authoring pair archives (roster-swap)." **Fix 2 shifts KB-3's roster lifecycle — audit EVERY affected assertion, not just the two above:** the authoring pair (TASK-BUILDER/REVIEWER) now archives at **Go(KB-3)** (roster-swap), and the newly-spawned ExecuteTasks pair then archives at the **Review spawn** (predecessor archival) — so KB-3's `sub_agent_archived` goes **×2 → ×4**. The ~line 704 assertion ("the authoring pair archived on the Review spawn", ×2) BREAKS — restructure it (authoring pair archived on Go ×2; execute pair archived on Review spawn ×2) or re-point it. Phase-6b's chain-close invariant (`rec.archives` covers `rec.creates`) and the session-naming recording must account for KB-3's new TASK-EXECUTOR/TASK-EXECUTOR-REVIEWER sessions (named + archived like every roster session). The two-run re-run (3.3) is the safety net, but reconcile every count/timing assertion the Tasks-roster shift touches proactively.
- [x] 3.2 `openspec/changes/add-e2e-flow-suite/design.md`: the phase-7 assertion (~line 112) reconciles ×2 → ×4 (note: the app now audits all refusals — close-e2e-flow-divergences); phase 4 (~line 90) holds as written (confirm — no change, or a confirming note).
- [x] 3.3 Re-run the two-run hermetic proof (`e2e/full-flow/run.sh`) against the corrected app — both runs PASS, strays 0/0, repo porcelain clean. The suite stays green as the gate.

## 4. Accepts documented + runbook closed

- [x] 4.1 Divergences 3/4/5 are recorded as decisions in design D3 (this change). Optional (only if trivial, not required): divergence 4's 404 message reword ("has no artifact version yet").
- [x] 4.2 `kanbyte/docs/E2E_FLOW_TEST_PLAN.md` §11: mark the five divergences RESOLVED — 1+2 fixed by this change, 3+4+5 accepted (design D3) — each with a pointer to close-e2e-flow-divergences, so the runbook no longer lists them as open follow-up candidates.

## 5. Close-out

- [x] 5.1 `openspec validate --all --strict` green; full `cargo test` green (baseline + the new unit tests); the Playwright suite green (the e2e settings extension + the wired WebUI legs).
- [x] 5.2 Parity untouched: `git diff` over `docs/parity-matrix.md` + `tests/parity_matrix_coverage.rs` + the AGENT_API endpoint surface EMPTY (Fix 1 reuses `stage_action_refused`; Fix 2 reuses `SubAgentArchived` — no new EventKind, no new route).
- [x] 5.3 GLOSSARY add-only if any new term (likely none — internal refinements); additive commits; push.