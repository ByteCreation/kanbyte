# Proposal

## Why

The owner's request: **a full end-to-end test, as per the description of Flow.drawio (the XML source of truth — the diagram is pinned), that an agent can run** — from the brief all the way through every task status to complete. kanbyte exists to have agents **create code**, so the test must prove that code-creation capability end-to-end, with four guarantees on the generated code: **(a)** it cannot impact the kanbyte application, **(b)** it is isolated for the test, **(c)** it is checked to have worked and delivered what was expected, **(d)** it is easily deleted at the end of the test so the run can be rerun.

The owner's follow-up asks (after the first spec): **the config entered into the configuration page must be part of this — all config must work, be enterable, and connect/work as intended**; and **there is a WebUI that needs testing, and anything in the WebUI must have an API accessible via agents to operate it too** (the repo's "one state, two doors" parity invariant).

## What's in place already (verified against code, 2026-12-22)

- **The whole chain is drivable over HTTP**: the parity API (AGENT_API.md §5) walks Brief → green-light → create-spec → create-tasks → go → todos → execution-complete → review-outcome → test-outcome → Done — every transition a real endpoint with real guards, events, and idempotency.
- **Live-spawn mechanics exist and are real**: the lifetime owning agent + per-stage rosters (`{ref} {ticket type} {session identifier}` naming), herdr workspaces/tabs, stage prompts with connection headers, chain close at Done — all landed (align-agent-lifecycle, add-session-naming, add-herdr-ticket-workspaces) but exercised only piecewise (cargo feature tests against fakes; Playwright against a stateless shim). **No suite walks the whole flow with live spawn ON.**
- **The hermetic boot pattern exists**: `e2e/webserver.sh` (throwaway DB, dead `HERDR_BIN`, shimmed `OPENCODE_API_URL`, process-env-wins isolation) + `e2e/opencode-shim.mjs` (stateless rule-based stand-in). The isolation contract — "no real sessions, no real workspaces/tabs, strays 0/0" — is established.
- **A transition-level full chain exists**: `tests/api_full_chain.rs` walks Brief→Done with seeded artifacts — no live spawn, no code generation, no filesystem, no cleanup story.
- **The isolation hinge (found this pass)**: the OpenCode adapter's `create_session` sends `{title, model?}` ONLY — **no working-directory parameter** (`src/infra/opencode/mod.rs`). Generated code lands wherever the OpenCode server process is rooted. So isolation is structural, not per-session: the suite controls it by which OpenCode endpoint the app talks to and where that endpoint is rooted.

## Gaps this change closes

1. No full-flow E2E: nothing walks the entire Flow.drawio chain through the parity API with the live-spawn mechanics on.
2. No generated-code story: the code agents create is never exercised, delivered-against-expectation-checked, or cleaned up by any suite.
3. No isolation contract for code generation: generated code could land in the repo, the real OpenCode server's root, or real herdr.
4. No agent-runnable, rerunnable entry point: no single command an agent executes to prove the application works end to end.
5. Settings coverage is not E2E-tested: no suite proves all 11 registry settings are enterable AND connect/work as intended (the existing `settings.spec.ts` covers a few keys' mechanics, not all keys or the behavioral effects).
6. WebUI + parity is not verified per-run in one entry point: the parity invariant (every UI control has an agent-operable API path) is enforced at build time by the E-gate, but no single command proves the WebUI works AND parity holds end to end.

## What Changes

- **A comprehensive e2e suite** at `e2e/full-flow/` — one entry point orchestrating **three legs**: **(A)** a hermetic API full-flow (bash orchestrator + node harness + a full-flow copy of the OpenCode shim with sequential session ids and a JSONL recording) boots a fresh app instance, walks Brief→Done, asserts every phase, cleans up — covering BOTH Flow.drawio rework branches (the review's "if no" and the test-failure's "if any test fails"; reviewer condition, resolution (a): walked, not adjudicated) — hermetic mode (shim — deterministic, the gate) + an optional live mode (a dedicated real OpenCode instance rooted at the workspace — supervised, cost-bearing, non-gating); **(B)** a settings-coverage leg (all 11 registry keys enterable through BOTH doors — the settings page form AND the parity API — validated, resolved, and behavior-driving effects observed: spawn gating, endpoint connection, the model pin chain, the connection header); **(C)** a WebUI + parity leg wiring the existing Playwright suite + the E-gate coverage check + the dual-path contract pilots into the entry point (the WebUI tested against the app as served; every UI control has an agent-operable API path; UI path == API path).
- **Scripted-agent model**: the harness plays the spawned agents' API work (todos minted/transitioned, blocker notes, outcomes) and writes the pinned proof artifact into the isolated workspace; the shim records sessions/prompts/renames/archives for naming + delivery + chain-close assertions.
- **The isolation contract (a + b)**: per-run workspace (env-driven, `mktemp` default), throwaway DB, hermetic herdr, dedicated shim-or-rooted-server endpoint, repo git-clean assertion before AND after.
- **Generated-code verification (c)**: the brief pins a deterministic artifact contract (exact path, exact content, executable output); the suite verifies presence/content/behavior, records evidence, fails on mismatch.
- **Cleanup + rerun (d)**: trap-based teardown (workspace, processes, strays), documented two-run proof.
- **Docs**: `docs/E2E_FLOW_TEST_PLAN.md` — the agent-runnable plan (the design's phase plan, landed as the operational runbook); GLOSSARY add-only.

**No API delta**: the suite rides the existing parity endpoints — no routes, no parity-matrix delta, no E-gate change, no scopes. **No kanbyte `src/` changes expected**: the suite is test-only harness code; if a harness gap ever forces an app change, that stops and becomes a separate change (escalation rule, design D8).

Out of scope: a browser-driven flow walk (Leg A is API + filesystem; the WebUI is tested via Leg C's Playwright suite, which drives the real UI); real-LLM determinism (the live leg reports, it does not gate); CI wiring (documented, not required here); the nginx-front leg (deferred per G4's adjudicated scope note); new WebUI test code where the existing Playwright suite already covers a control (Leg C reuses, it does not duplicate).

## Impact

- New capability `e2e-flow-suite` (ADDED delta; base specs unpromoted — stacking stands). Stacked on every landed change — the suite rides their endpoints and mechanics (pipeline, todos, live spawn, registry, workspaces, lifecycle, naming, recovery surface untouched).
- Affected code: **none in `src/`** — test-only harness under `e2e/full-flow/` + an extension of `e2e/settings.spec.ts` (the Leg B UI door, all keys) + `docs/` + GLOSSARY. Leg C REUSES the existing `e2e/*.spec.ts` suite + `tests/parity_matrix_coverage.rs` (runs them; does not modify the parity discipline). Additive commits only. kanbyte contains NO LLM logic — the harness is scripted control flow and assertions, never model inference (the live leg's inference happens in the external OpenCode instance, exactly as in production).