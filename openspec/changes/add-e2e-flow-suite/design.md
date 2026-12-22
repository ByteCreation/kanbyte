# Design

## D1 — the isolation contract: project directory management (owner guarantees a + b)

The app's output is **generated code**. It SHALL be excluded from the kanbyte project itself — structurally, by directory management, never by convention or hope. The strategy in one rule: **the project directory and the output directory are always disjoint; generated code — in any language, any framework — is written only inside the output directory.**

### The directory layout (the output directory)

Every run gets a per-run root `<WS>` (env `KANBYTE_E2E_WORKSPACE`, default a fresh `mktemp -d`), OUTSIDE the repo tree:

```
<WS>/
├── work/          # the agents' world — EVERY generated file lands here, nothing else
├── evidence/      # assertion log, shim recording, artifact snapshot
└── db.sqlite      # the throwaway app database (DATABASE_URL env → here)
```

The kanbyte repo is the PROJECT directory: read-only to the test, never the cwd of anything the suite spawns, never written by any spawned process.

### Why this holds for ANY framework / language

The containment is the **filesystem + process cwd**, not a framework hook. Whatever the generated code is — a Rust crate, a Python package, a JS/React app, a shell script — the process that writes it has its cwd at `<WS>/work` (live mode: the dedicated OpenCode instance's process cwd; hermetic mode: the shim, which records the target). There is no `.gitignore`, no build-tool config, no language sandbox to misconfigure — **the directory boundary IS the sandbox**. A generated `node_modules/`, a Rust `target/`, a Python `.venv/` all land inside `<WS>/work/` and are removed with it at teardown.

### The three structural levers

Generated code is contained **structurally**, by three levers — never by hope:

1. **The workspace**: every run gets a per-run root `<WS>` (env `KANBYTE_E2E_WORKSPACE`, default a fresh `mktemp -d`). Inside: `work/` (the agents' world — every generated file lives here), `evidence/` (assertion log, shim recording, artifact snapshot), and `db.sqlite` — the throwaway database lives IN the workspace (`DATABASE_URL` env pointed at it — the established `E2E_DATABASE_URL` pattern), so trap teardown removes it with everything else and no database file ever touches the repo. (Reviewer note — the chosen location is `<WS>/db.sqlite`; the repo stays clean PHYSICALLY and the git-clean assertion is the enforcement backstop; the `storage/app/*` gitignore precedent would also keep a developer-local boot clean.) The kanbyte repo is NEVER the cwd of anything the suite spawns.
2. **The OpenCode endpoint**: the app's `OPENCODE_API_URL` points at (hermetic mode) the full-flow shim, or (live mode) a **dedicated real OpenCode instance launched with its process cwd = `<WS>/work`**. The adapter sends no working directory (the hinge found in the proposal), so the server's root IS the containment — generated code physically cannot leave `<WS>/work` in either mode. The developer's real server (`.env`'s `OPENCODE_API_URL`) is never touched; the suite's process env wins over `.env` (the established `webserver.sh` pattern).
3. **herdr**: hermetic mode points `HERDR_BIN` at a dead path (the established pattern — synthetic tab handles, DB records still attach, no real workspace/tab). Live mode MAY use the real herdr; workspaces are labeled by ticket reference and the run's refs are cleaned in teardown (D6).

### Enforcement — asserted, not assumed

- **Repo integrity**: `git -C <repo> status --porcelain` recorded before the run AND after teardown; ANY diff fails the run (guarantee a, enforced).
- **Workspace tree**: a post-run snapshot asserts every generated file is under `<WS>/work/`; anything outside fails the run (guarantee b).
- **Lifecycle**: create (fresh `<WS>` per run) → generate → verify (the D5 artifact contract) → teardown (trap removes the whole `<WS>`; `--keep-evidence` preserves `evidence/`). Rerun = fresh `<WS>`, zero carried state (guarantee d).

Secrets: the run's seed token is a random value generated into the env per run — never committed, never in an example (N2).

## D2 — suite architecture: one entry point, three legs

The E2E suite is a **comprehensive** suite — one entry point (`e2e/full-flow/run.sh`) orchestrating three legs, each proving one of the owner's guarantees; together they prove the application works end to end across the API, the settings surface, AND the WebUI, with parity holding throughout:

| Leg | What it proves | Harness | Source |
| --- | --- | --- | --- |
| **A — API full-flow** | the Brief→Done state machine + the generated code (isolation, verification, cleanup, rerun) | `harness.mjs` (hermetic API + filesystem) | new (this change; D3–D8) |
| **B — settings** | every registry setting can be entered, is validated, resolves, and connects / works as intended | API door (hermetic) + UI door (Playwright form) | new comprehensive leg (D9) |
| **C — WebUI + parity** | the WebUI is tested; every UI control has an agent-operable API parity path; the UI path == the API path | the existing Playwright suite + the E-gate coverage check | existing coverage, wired in (D10) |

Leg A is the hermetic API suite (its own boot, throwaway DB, shim copy — D3–D8 below). Legs B + C run against the app AS SERVED. `e2e/full-flow/` holds the new harnesses (Leg A + the Leg B API door); Leg C REUSES the existing `e2e/*.spec.ts` suite + `tests/parity_matrix_coverage.rs` (no duplication — D10). The entry point runs all three legs + the two-run proof (Leg A) and reports a unified per-leg verdict + evidence. `run.sh` flags: `--keep-evidence`, `--live` (D7), `--repo <path>`, `--legs <a,b,c>` (a subset; default all).

Leg A's files: `webserver.sh` (the full-flow boot copy — throwaway DB, shim port env-driven, clear of 8000/8080/8897/8899/49374), `opencode-shim.mjs` (the full-flow copy, extended per D3 — sequential session ids; JSONL recording), `harness.mjs` (the agent brain — D3/D4). Env-driven everything (ports, workspace, repo path, live mode) — portability per the repo's conventions. No app code; no new endpoints.

## D3 — the scripted-agent model + the shim extension

In hermetic mode there is no LLM: **the harness plays the spawned agents**. After kanbyte spawns a roster against the shim (real session records, real runs, real events, real tab records), the harness performs what those agents would do through the API — minting todos, transitioning statuses, recording blocker notes, delivering outcomes — exactly the work AGENT_API.md §5 documents for executing agents. This keeps the suite deterministic and fast while exercising kanbyte's REAL machinery end to end (the R4 "no mocked backend" spirit: the app under test is the real binary with real SQLite, real services, real endpoints; the shim stands in only for the EXTERNAL OpenCode server, the same adjudication as the Playwright suite).

The shim copy gains two things over the Playwright shim (rules preserved: `_gone`/`_archived` availability suffixes; auth ignored):

1. **Sequential session ids** — `ses_ff_1`, `ses_ff_2`, … (the deterministic `ses_e2e_new` would collapse owning + roster sessions into one id, breaking naming/archive assertions).
2. **JSONL recording** to `E2E_SHIM_LOG` (the harness points it at `<WS>/evidence/opencode-recording.jsonl`): every create (id + title), rename (id + title), prompt (id + text length + a hash of the connection-header markers), archive (id). This recording is the evidence for: **session naming** (`{ref} {ticket type} {session identifier}` — every title regex-checked against the canonical eleven roles + KANBYTE), **stage-prompt delivery** (the owning session receives the gated prompts with the connection header), and **chain close** (every spawned session id carries an archive record).

In live mode the shim is absent and the harness supervises instead of scripting (D7).

## D4 — the test plan: phase-by-phase (the Flow.drawio walk)

Pinned to `openspec/diagrams/Flow.drawio` (XML source of truth). Each phase: the action(s) + the assertions. The harness prints per-phase PASS/FAIL into `<WS>/evidence/plan.log`; any FAIL fails the run. "Human legs" (the green light) go through WITHOUT a bearer token (the HumanUi channel — attribution fidelity); pipeline triggers carry the run's seed token (Overseer-Agent); auto-advance records `auto` itself.

**Phase 0 — environment** (run.sh): preconditions (binary built, assets built, ports free, repo-clean baseline recorded); `<WS>` created; app + shim booted; health checks (`/up`, `GET /api/version`). Assertion: app up, shim listening, repo clean.

**Phase 1 — Generate Brief Ticket** (Flow module 1):
- `POST /api/tickets` — the brief: title "E2E proof-of-delivery"; description initially generic, then `PATCH /api/tickets/KB-1` to embed the MINTED reference into the description (exercises the content-update endpoint; the artifact contract is fixed in D5).
- With live spawn ON, brief creation spawns the **lifetime owning agent** + the **BRIEF roster**: assert via the shim recording — a session titled `KB-1 Brief KANBYTE` and one titled `KB-1 Brief BRIEF-REVIEWER`; via events — `ticket_created` (actor Overseer-Agent), `sub_agent_spawned` ×2, the owning `AgentRun` on the root.
- **Gate leg (negative, before the green light)**: `POST .../create-spec` → **422** + a `stage_action_refused` event; state unchanged (gated stops are never auto-recovered).
- **Human green light**: `POST .../green-light` (no token) → status `green-lit`, `human_green_light` with actor `human-UI`; idempotent retry → no duplicate event.

**Phase 2 — Generate Spec Ticket** (Flow module 2):
- `POST KB-1/create-spec` → **KB-2 Spec** generated, KB-1 closed (`ticket_closed`); roster swap: `KB-2 Spec SPEC-WRITER` + `KB-2 Spec SPEC-REVIEWER` sessions created; `KB-1 Brief BRIEF-REVIEWER` archived + tab closed (`sub_agent_archived`); the SPEC stage prompt delivered to the OWNING session (`KB-1 Brief KANBYTE`) — asserted from the recording's connection-header markers.
- Scripted SPEC-WRITER: mint 2 spec-content todos on KB-2 (`todo_created`), transition them complete. The spec ticket's artifact exists (find-or-create via todo creation).

**Phase 3 — Generate Tasks Ticket** (Flow module 3):
- `POST KB-2/create-tasks` → **KB-3 Tasks**, KB-2 closed; `KB-3 Tasks TASK-BUILDER` + `KB-3 Tasks TASK-REVIEWER` created; SPEC-* archived.
- Scripted TASK-BUILDER tasks out the spec: mint the work todos on KB-3, then exercise the **full todo lifecycle** the flow names:
  - todo A: `future` → `in-progress` → **pause** (`paused` event) → **resume** (`resumed`) → `complete`;
  - todo B: `in-progress` → **blocker note** (`PATCH /api/todos/{id}` description edit → `todo_description_updated`, artifact versions untouched) → `complete`;
  - todo C: `future` → `in-progress` → `complete`.
- `POST KB-3/update-prompt` (the Update control's channel) → `message_injected` with the update-specific detail.

**Phase 4 — Execute Tasks Ticket & Generate Review Ticket** (Flow module 4):
- `POST KB-3/go` → KB-3 `in-progress`, `stage_triggered`; execute roster `KB-3 Tasks TASK-EXECUTOR` + `KB-3 Tasks TASK-EXECUTOR-REVIEWER` created; TASK-BUILDER/TASK-REVIEWER archived. (Holds as written — close-e2e-flow-divergences D2 made it true: the L4 guard is roster-context keyed, and the same-ticket roster swap archives the outgoing authoring pair as the execute roster lands.)
- Scripted TASK-EXECUTOR does the work — **this is where the generated code is delivered (D5)**: the proof artifact files are written into `<WS>/work/`; the todos transition `in-progress` → `complete` as each item lands (the flow's "as each item is done it must be ticked").
- **Precondition leg (negative)**: `POST KB-3/execution-complete` while any actionable todo is incomplete → **422** + `stage_action_refused`; then complete the remainder → `execution-complete` → **KB-4 Review** generated with actor **`auto`**, KB-3 closed (the auto-advance driver).
- Best-effort heartbeat leg: `POST /api/agent-runs/{id}/heartbeat` on a live run (id from the spawn event detail where exposed, else the first Active run probed) → heartbeat recorded.

**Phase 5 — Execute Review Ticket & Generate Test Ticket** (Flow module 5, including the "If no" rework branch):
- `POST KB-4/go` → execute-review roster `KB-4 Review REVIEWER-BUILDER` + `KB-4 Review REVIEWER-REVIEWER`; TASK-EXECUTOR-* archived.
- **Rework branch (the flow's "If no")**: the scripted reviewer records a FINDING — `POST KB-4/todos` with `status: record-only` (the flow: findings are record-only todos); `POST KB-4/review-outcome {outcome: "rework", summary, findings: [todo id]}` → a **rework Tasks ticket** generated (artifact seeded with the summary; every finding todo gains a lineage-linked todo — `rework_ticket_created`; the original references persist; cycle-safe graph). KB-4 Review closes.
- The rework Tasks ticket is executed: `go` → roster → todos (the lineage todo + a fix todo) complete → `execution-complete` → a second Review ticket.
- Validation leg (negative): `review-outcome {outcome: "rework"}` without findings → **422**.
- `POST <Review#2>/review-outcome {outcome: "advance"}` → **Test ticket** generated, Review#2 closed.

**Phase 6 — Execute Test Ticket, the test-failure rework branch, and Done** (Flow module 6, including the "If any test fails" branch — the reviewer's condition, WALKED per Flow.drawio; the chain grows to eleven tickets):
- `POST <Test#1 = KB-7>/go` → `KB-7 Test TEST-BUILDER` + `KB-7 Test TEST-REVIEWER`; REVIEWER-* archived.
- Scripted TEST-BUILDER runs the flow's test set (the flow: "unit/integration tests PLUS a UI test") — each a todo, each verified by the harness (the (c) guarantee, performed as the test agent's work): artifact file present + content-equal (D5); `run.sh` executed → output equals the expected proof string; board endpoint renders the stage columns (the API-level UI proxy).
- **The failure leg (the flow's "If any test fails")**: Test#1's set includes ONE failing test (scripted by the harness playing the agent — the hermetic suite controls the test outcome): the finding is recorded as a record-only todo on Test#1 (the flow: findings are record-only), then `POST KB-7/test-outcome {outcome: "rework", summary, findings: [finding todo id]}` → a **rework Tasks ticket (KB-8)** generated carrying the failed-test findings (artifact seeded; lineage-linked todos; `rework_ticket_created`; original references persist); Test#1 closes. Validation leg (negative): `test-outcome {outcome: "rework"}` without findings → **422**.
- The rework Tasks ticket KB-8 is executed: `go` → roster → scripted executor fixes the artifact (corrects the contract bytes in `<WS>/work/`) → todos complete → `execution-complete` → **Review#3 (KB-9)** generated with actor `auto`, KB-8 closes. `POST KB-9/review-outcome {outcome: "advance"}` → **Test#2 (KB-10)** generated, Review#3 closes.
- **The pass leg**: `POST KB-10/go` → TEST-* roster; scripted TEST-BUILDER re-runs the FULL set → ALL pass (the fix verified: artifact content-equal, `run.sh` output correct, board columns render) → todos complete → `POST KB-10/test-outcome {outcome: "advance"}` → the **Done ticket (KB-11) — born terminal** (`status: done` at birth; `ticket_created`), Test#2 closes.
- **Chain close** (align-agent-lifecycle): assert every live roster chain-wide archived — TEST-* INCLUDED (`sub_agent_archived` for each), the lifetime owning agent archived, and every session id from the shim recording carries an archive record (OpenCode soft-archive; kanbyte archives, never destroys). The hermetic handle-clearing mechanism (reviewer note): the run summaries' `has_tab` flag (the board payload per add-session-recovery D6) is the API-observable surface — hermetic mode asserts cleared handles through it; live mode — the run's workspaces closed in teardown (D6).
- **Done-terminal legs**: every action on the Done ticket refuses 409 (green-light, create-spec, go, review-outcome, test-outcome, execution-complete, PATCH, DELETE, assign-agent, reconnect/restart-session); `GET .../history` stays fully queryable (200) and carries the `db_id`.

**Phase 7 — verification & evidence** (the (c) guarantee, independent of the phases that produced it):
- Artifact contract re-checked from scratch (D5); workspace tree snapshot (nothing outside `<WS>/work` was created by agent work); **chain inventory** — eleven tickets in issuance order (KB-1…KB-11), stage sequence [Brief, Spec, Tasks, Review, Tasks, Review, Test, Tasks, Review, Test, Done], every predecessor closed, Done terminal; event-log completeness — the full exercised vocabulary present: `ticket_created`, `human_green_light`, `stage_triggered`, `stage_action_refused` (×4 — the gate, the precondition, AND both rework-without-findings branches: every engine refusal is audited — close-e2e-flow-divergences D1 resolved the bare-422 divergence, runbook §11 note 1), `todo_created`, `todo_status_changed`, `todo_description_updated`, `paused`, `resumed`, `message_injected`, `sub_agent_spawned`, `sub_agent_archived`, `ticket_closed`, `rework_ticket_created` (×2 — the review and test-failure branches); actor attribution per leg (HumanUi green light, Overseer-Agent triggers, `auto` advance).
- Session-naming assertion over the WHOLE recording: every title matches `^KB-\d+ (Brief|Spec|Tasks|Review|Test|Done) (KANBYTE|BRIEF-REVIEWER|SPEC-WRITER|SPEC-REVIEWER|TASK-BUILDER|TASK-REVIEWER|TASK-EXECUTOR|TASK-EXECUTOR-REVIEWER|REVIEWER-BUILDER|REVIEWER-REVIEWER|TEST-BUILDER|TEST-REVIEWER)$` (the GLOSSARY "Session naming" format + the canonical roles).
- Repo re-asserted clean (D1). Evidence bundle: `plan.log`, `opencode-recording.jsonl`, artifact snapshot, assertion summary — kept or removed per D6.

**Phase 8 — cleanup & rerun** (the (d) guarantee): trap teardown (D6); then the **two-run proof**: the orchestrator runs the WHOLE suite twice back to back (fresh DB — references restart at KB-1; fresh workspace) and both runs must PASS with zero strays — rerunnability demonstrated, not claimed.

## D5 — the generated-code contract (the (c) guarantee's object)

The brief pins a deterministic, machine-verifiable artifact contract — the flow's "checked to make sure it worked and delivered what's expected":

- `<WS>/work/proof/kanbyte-e2e-proof.txt` — exact content: `KANBYTE-E2E-PROOF-OK` (single line, exact bytes).
- `<WS>/work/proof/run.sh` — executable; its stdout equals exactly `PROOF-OK`.
- The contract lives in the harness (single source), is embedded into the brief description at phase 1 (so the flow's agents "know" the deliverable), and is verified twice: during execution (phase 4/6, as the test agent's work) and independently at phase 7 (from scratch, post-Done). Any mismatch — missing file, wrong bytes, non-executable, wrong output — fails the run with the diff in the evidence log.

In live mode the REAL agents produce these files; the contract is the same, so verification is deterministic even though the writer is an LLM (the brief's wording pins the bytes). The live leg reports mismatches for adjudication rather than silently passing (D7).

## D6 — cleanup & rerunnability (the (d) guarantee)

- **Trap-based teardown** (run.sh): on ANY exit path — kill the app + shim, remove `<WS>` entirely (workspace, DB, evidence), release ports. `--keep-evidence` preserves `<WS>/evidence` for debugging (the workspace root is still removed).
- **Stray checks**: ports free after teardown; no orphan app/shim processes; live mode additionally closes the run's herdr workspaces by label (the refs are known — label-resolved, the `close_workspace` mechanism) and asserts zero run-labeled strays. hermetic mode: the dead herdr bin means nothing real was ever created — the check is that no real workspace label appeared (nothing to close).
- **Rerun**: every run starts from zero state (fresh DB — deleted on boot; fresh `<WS>`; references restart at KB-1). The two-run proof (D4 phase 8) is part of the gate: a second consecutive run must pass untouched. Live-mode strays from a FAILED run are cleaned by the same label-resolved teardown (the plan documents the manual fallback: `herdr workspace list` + close by label).

## D7 — the live leg (optional, cost-bearing, non-gating)

`--live` boots a dedicated REAL OpenCode instance (`opencode serve` on a free port, process cwd = `<WS>/work`, credentials from env only) and points the app at it. The harness switches from scripted-agent to **supervisor**: it drives the same triggers, then POLLS to settled (tickets/todos/events reach the expected state within a timeout) instead of performing the work; verification (D5) is identical — the real agents' output is checked against the same contract. Failure behavior: the live leg REPORTS (per-phase verdicts + evidence) and exits non-zero on a genuine violation, but the GATE is the hermetic suite — the live leg is run as evidence (the owner's "run it to check the application actually works as intended"), adjudicated per run, never wired as a blocking CI requirement. Cost note documented: real LLM turns across the eleven-ticket chain with rosters — minutes to hours depending on the node. Two-run scope (reviewer note): the TWO-RUN PROOF (D4 phase 8) is the HERMETIC gate requirement only — the live leg runs ONCE per build report as evidence (adjudicated); nobody attempts a two-run live proof.

## D8 — no app delta + the escalation rule

The suite rides existing parity endpoints ONLY: no routes, no scopes, no events added — the parity matrix, AGENT_API endpoint surface, and the E-gate are untouched (the suite adds no API; the runbook documents which existing endpoints each phase uses). **Escalation rule**: the harness must not require kanbyte `src/` changes; if a phase reveals an app gap (e.g. a needed run listing), the builder STOPS, reports the gap, and it becomes a separate change — the suite never mutates the application it tests (guarantee a, enforced structurally here too).

## D9 — the settings coverage leg (owner: "all config works, can be entered, and connects / works as intended")

The settings surface is tested through **BOTH doors** (the parity invariant — decision 9) covering **all 11 registry keys** (`theme`, `live_spawn`, `opencode_model`, `opencode_api_url`, `herdr_bin`, `heartbeat_timeout_seconds`, `stall_timeout_seconds`, `high_thinking`, `kanbyte_api_base`, `opencode_password`, `agent.default_assigned`):

1. **Enterable + validated + resolved (API door, hermetic)**: for every non-secret key, a valid value via `PUT /api/settings/{key}` (the settings page's Save door) → 200 + `source: db` + the value; an invalid value → 422 naming the key's rule (the registry's `validate`: theme `light|dark`, booleans `true|false`, positive-integer seconds, http(s) URL with host, `providerID/modelID`, the agent-name shape); `DELETE` clears → falls back to the env/default tier. The secret (`opencode_password`) lists valueless and refuses PUT/DELETE 404 (locked — D5). `GET /api/settings` shows all 11 resolved (db → env → default).
2. **Enterable through the page (UI door, Playwright)**: every enterable key entered through the settings page form (the master-detail shell's draft-then-save — EXTENDING `e2e/settings.spec.ts`, which today covers only a few keys) → the save fires ONE PUT per changed field through the parity endpoint → the row's source badge flips to `db` → the value resolves. The secret row renders locked ("Set via environment", no edit control).
3. **Connects / works as intended (behavioral effect — the guarantee's teeth)**: the behavior-driving settings' effects are ASSERTED, not just stored:
   - `live_spawn` — gates the spawn (Leg A runs with it on; an off-probe → no spawn).
   - `opencode_api_url` — the app connects there (Leg A points it at the shim); a dead-URL probe → the spawn fails SOFT (`agent_spawn_failed`, the transition stands).
   - `agent.default_assigned` + `opencode_model` — the Go-time pin chain resolves the model from the registry pin / default-assigned / global tier (asserted from the shim's recorded create body).
   - `kanbyte_api_base` — carried in the connection header (asserted from the shim's recorded header marker).
   - `high_thinking` — the reviewer's thinking level (asserted from the shim's recorded spawn metadata).
   - `herdr_bin` — a dead path → synthetic tab handles (the `has_tab` surface).
   - `theme` — the server-rendered head script applies it (settings.spec.ts already proves this).
   - `heartbeat_timeout_seconds` / `stall_timeout_seconds` — enterable + validated + resolved (the supervisor's timing is exercised by the stall-recovery suite; the settings leg proves they take effect live).

The leg proves "all config can be entered" (parts 1 + 2, every key through both doors) AND "connects / works as intended" (part 3, every behavior-driving key's effect observed). No setting is stored-but-inert.

**Probe isolation (reviewer note — binding)**: the behavioral probes mutate registry state the flow walk depends on (especially the `opencode_api_url` dead-URL probe and the `live_spawn` off-probe). The runbook makes the ordering explicit: probes run **AFTER the chain walk completes**, or on a **dedicated fresh-DB section**, and **each probe DELETEs its key back to env/default before the next assertion** — so probe state can never leak into a flow phase or into the two-run proof. Task 7.1's DELETE-restore discipline extends to every 7.2 probe.

## D10 — the WebUI + parity leg (owner: "a webui that needs testing and anything in the webui ought to have an api accessible via agents to operate too")

The WebUI is tested and the parity invariant — **every UI control has an agent-operable API path; the UI path and the API path are ONE state through two doors** — is verified end to end by REUSING the repo's existing parity machinery (no duplication):

1. **The WebUI is tested (Playwright)**: the existing `e2e/*.spec.ts` suite drives the real WebUI against the app AS SERVED (no mocked backend — R4) — the board (`board.spec.ts`), the card controls (`controls.spec.ts`: green light, create spec/tasks, go, update, brief, red X, review, the todo popup, the launch menu), the settings page (`settings.spec.ts`), todos (`todos.spec.ts`), history + SSE (`history-sse.spec.ts`), done + stall (`done-and-stall.spec.ts`), session recovery (`session-recovery.spec.ts`), the agent registry (`agent-registry.spec.ts`). Leg C runs these as part of the entry point.
2. **Every UI control has a parity endpoint (the E-gate)**: `cargo test --test parity_matrix_coverage` — the gate that fails when a route is missing from the parity matrix, the matrix documents a phantom endpoint, a board-ui control family (R1–R7 + F9) is unmapped, an endpoint lacks its reverse-coverage trigger, or the route tally drifts. Leg C runs it, proving AT RUNTIME that **anything in the WebUI has an API path** (24 forward rows, 46 reverse-coverage rows, no drift).
3. **The two doors agree (the dual-path contract)**: the contract harness (`tests/contract/parity.rs` + the Playwright `e2e/contract.spec.ts`) proves the UI path and the API path produce identical state + identical event-log shape with **ONLY the actor differing** (api-parity R2). Leg C runs the contract pilots.

Leg C adds **no new test code where coverage exists** — it wires the existing Playwright suite + the E-gate + the contract harness into the entry point and reports a unified verdict. What it adds: the parity invariant is ENFORCED, not assumed — if a route drifts from the matrix or a control family goes unmapped, Leg C fails. (The owner's "anything in the webui ought to have an api accessible via agents" is exactly the E-gate's contract; the suite runs it every run.)