# Tasks

## 1. Harness scaffolding (`e2e/full-flow/`)

- [ ] 1.1 `run.sh` — the single entry point: precondition checks (binary built, assets built, ports free, repo-clean baseline via `git status --porcelain`), `<WS>` creation (env `KANBYTE_E2E_WORKSPACE`, default fresh `mktemp -d`; `work/` + `evidence/`), trap-based teardown (D6: kill app+shim, remove `<WS>`, stray checks; `--keep-evidence` preserves the evidence dir), flags `--keep-evidence` / `--live` / `--repo <path>`; env-driven ports (clear of 8000/8080/8897/8899/49374); runs the harness and propagates its verdict
- [ ] 1.2 `webserver.sh` — the full-flow boot copy (the `e2e/webserver.sh` pattern, own DB file `e2e-fullflow.sqlite` deleted on boot + `migrate --force`, `KANBYTE_LIVE_SPAWN=on`, process env wins over `.env`, seed token = a per-run random value generated into the env only — N2, never committed); the existing `e2e/` suite stays untouched
- [ ] 1.3 `opencode-shim.mjs` — the full-flow copy, extended per design D3: sequential session ids (`ses_ff_1`, `ses_ff_2`, …), JSONL recording to `E2E_SHIM_LOG` (create id+title, rename id+title, prompt id+length+connection-header marker hash, archive id), the existing availability rules preserved (`_gone`/`_archived` suffixes); the Playwright shim is NOT modified (its specs rely on the deterministic `ses_e2e_new`)

## 2. Flow phases 1–3 — brief, spec, tasks (design D4)

- [ ] 2.1 `harness.mjs` skeleton: typed API client (the `e2e/helpers/api.ts` resource shapes), per-phase PASS/FAIL logging into `<WS>/evidence/plan.log`, human-leg calls WITHOUT a bearer token (HumanUi channel) + Overseer legs with the run's seed token, evidence bundle writer
- [ ] 2.2 Phase 1 — brief creation + description PATCH embedding the minted reference; shim-recording assertions (`KB-1 Brief KANBYTE` owning + `KB-1 Brief BRIEF-REVIEWER` sessions, `sub_agent_spawned` ×2, owning run on the root); the gate negative leg (create-spec before green light → 422 + `stage_action_refused`, state unchanged); the human green light (actor `human-UI`) + idempotent retry (no duplicate event)
- [ ] 2.3 Phase 2 — create-spec: KB-2 Spec generated, KB-1 closed, SPEC-WRITER/SPEC-REVIEWER sessions (`KB-2 Spec …`), BRIEF-REVIEWER archived + tab closed, the SPEC stage prompt delivered to the OWNING session (connection-header markers from the recording); scripted SPEC-WRITER mints 2 spec todos and completes them
- [ ] 2.4 Phase 3 — create-tasks: KB-3 Tasks, KB-2 closed, TASK-BUILDER/TASK-REVIEWER created, SPEC-* archived; scripted TASK-BUILDER exercises the FULL todo lifecycle: pause→resume on todo A, blocker description edit on todo B (artifact versions untouched), the future→in-progress→complete path on todo C; the update-prompt leg (`message_injected`, update-specific detail)

## 3. Flow phase 4 — execute + the generated code (design D4/D5)

- [ ] 3.1 `go` on KB-3: in-progress + `stage_triggered`; TASK-EXECUTOR/TASK-EXECUTOR-REVIEWER created; TASK-BUILDER/TASK-REVIEWER archived; the scripted executor writes the D5 artifact contract into `<WS>/work/proof/` (exact bytes + executable `run.sh` printing `PROOF-OK`) and ticks the todos complete as items land
- [ ] 3.2 The precondition negative leg (execution-complete with an incomplete todo → 422 + `stage_action_refused`) then the real `execution-complete` → KB-4 Review generated with actor `auto`, KB-3 closed; the best-effort heartbeat leg on a live run (id from the spawn event detail where exposed, else the first Active run probed)

## 4. Flow phase 5 — review + the rework branch (design D4)

- [ ] 4.1 `go` on KB-4: REVIEWER-BUILDER/REVIEWER-REVIEWER created, TASK-EXECUTOR-* archived; the scripted reviewer records a FINDING (record-only todo); `review-outcome rework` with summary + findings → the rework Tasks ticket (artifact seeded, lineage-linked todos, `rework_ticket_created`, original references persist); KB-4 Review closes
- [ ] 4.2 The rework Tasks ticket executed (go → roster → lineage + fix todos complete → execution-complete → Review#2); the rework-without-findings negative leg (422); `review-outcome advance` on Review#2 → the Test ticket generated, Review#2 closed

## 5. Flow phase 6 — test + Done + chain close (design D4)

- [ ] 5.1 `go` on Test: TEST-BUILDER/TEST-REVIEWER created, REVIEWER-* archived; the scripted TEST-BUILDER runs the flow's test set as todos — artifact content check, `run.sh` executed-output check, board-columns check — each verified and ticked complete
- [ ] 5.2 `test-outcome advance` → the Done ticket BORN TERMINAL (`status: done` at birth), Test closed; the test-outcome-rework-without-findings negative leg (422); **chain-close assertions**: every roster chain-wide archived (TEST-* included), the owning agent archived, EVERY session id from the shim recording carries an archive record
- [ ] 5.3 The Done-terminal legs: every action on the Done ticket refuses 409 (green-light, create-spec, go, review-outcome, test-outcome, execution-complete, PATCH, DELETE, assign-agent, reconnect/restart-session); history stays queryable (200) carrying the `db_id`

## 6. Verification, evidence, cleanup, rerun (design D4 phases 7–8, D5, D6)

- [ ] 6.1 Phase 7 — independent re-verification: the artifact contract re-checked from scratch (post-Done), workspace tree snapshot (nothing outside `<WS>/work`), event-log completeness (the full exercised vocabulary + actor attribution per leg), the WHOLE-recording session-naming regex (`^KB-\d+ (Brief|Spec|Tasks|Review|Test|Done) (KANBYTE|BRIEF-REVIEWER|SPEC-WRITER|SPEC-REVIEWER|TASK-BUILDER|TASK-REVIEWER|TASK-EXECUTOR|TASK-EXECUTOR-REVIEWER|REVIEWER-BUILDER|REVIEWER-REVIEWER|TEST-BUILDER|TEST-REVIEWER)$`), repo re-asserted clean
- [ ] 6.2 Phase 8 — the TWO-RUN PROOF: the orchestrator runs the whole suite twice back to back (fresh DB — references restart at KB-1; fresh `<WS>`), both PASS with zero strays; teardown stray checks (ports free, no orphan processes; live mode: run-labeled herdr workspaces closed by label, zero strays)
- [ ] 6.3 The live leg (design D7): `--live` boots a dedicated real OpenCode instance with process cwd = `<WS>/work` (credentials env-only), the harness switches to supervisor mode (poll-to-settled instead of scripted work), the same D5 contract verified; documented cost-bearing + non-gating; run ONCE as evidence for the build report (adjudicated, not wired into CI)

## 7. Docs + close-out

- [ ] 7.1 `docs/E2E_FLOW_TEST_PLAN.md` — the agent-runnable plan landed as the operational runbook (design D4's phase walk + the D5 contract + the D6 cleanup/rerun procedure + the live-leg procedure), pinned to `openspec/diagrams/Flow.drawio` (XML source of truth); `GLOSSARY.md` ADD-ONLY (full-flow e2e suite; scripted agent; generated-code contract; two-run proof)
- [ ] 7.2 No-API-delta confirmation: the parity matrix, AGENT_API endpoint surface, and `tests/parity_matrix_coverage.rs` are UNTOUCHED (the suite adds no routes/scopes/events — design D8); `openspec validate --all --strict` green; full `cargo test` still green (no `src/` changes — the escalation rule: any app gap STOPS and reports, it does not get patched in-suite)
- [ ] 7.3 Close-out report: the two-run hermetic proof output + the single live-leg run (evidence paths, per-phase verdicts, artifact verification result, repo-clean assertion, stray count 0/0); additive commits only