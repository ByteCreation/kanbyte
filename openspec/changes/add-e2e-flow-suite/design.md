# Design

## D1 — the isolation contract (owner guarantees a + b)

Generated code is contained **structurally**, by three levers — never by hope:

1. **The workspace**: every run gets a per-run root `<WS>` (env `KANBYTE_E2E_WORKSPACE`, default a fresh `mktemp -d`). Inside: `work/` (the agents' world — every generated file lives here), `evidence/` (assertion log, shim recording, artifact snapshot), `db.sqlite` (the throwaway database). The kanbyte repo is NEVER the cwd of anything the suite spawns.
2. **The OpenCode endpoint**: the app's `OPENCODE_API_URL` points at (hermetic mode) the full-flow shim, or (live mode) a **dedicated real OpenCode instance launched with its process cwd = `<WS>/work`**. The adapter sends no working directory (the hinge found in the proposal), so the server's root IS the containment — generated code physically cannot leave `<WS>/work` in either mode. The developer's real server (`.env`'s `OPENCODE_API_URL`) is never touched; the suite's process env wins over `.env` (the established `webserver.sh` pattern).
3. **herdr**: hermetic mode points `HERDR_BIN` at a dead path (the established pattern — synthetic tab handles, DB records still attach, no real workspace/tab). Live mode MAY use the real herdr; workspaces are labeled by ticket reference and the run's refs are cleaned in teardown (D6).

**Repo integrity is asserted, not assumed**: the harness records `git -C <repo> status --porcelain` before the run and after teardown; ANY diff fails the run (guarantee a, enforced). The throwaway DB (`E2E_DB_FILE`-style, deleted on boot — the existing pattern) keeps the app's state out of the repo too. Secrets: the run's seed token is a random value generated into the env per run — never committed, never in an example (N2).

## D2 — suite architecture

`e2e/full-flow/` — standalone, independent of the Playwright suite (no shared boot; its own DB file, its own shim copy — the existing `opencode-shim.mjs` stays untouched so the Playwright specs keep their deterministic `ses_e2e_new`):

- `run.sh` — the single entry point: precondition checks (binary, assets, ports free, repo clean baseline), `<WS>` creation, app boot (`webserver.sh`-pattern: fresh DB, `migrate --force`, shim, `KANBYTE_LIVE_SPAWN=on`, env wins), harness run, evidence report, trap-based teardown (D6). Flags: `--keep-evidence`, `--live` (D7), `--repo <path>`.
- `webserver.sh` — the full-flow boot copy (throwaway DB `e2e-fullflow.sqlite`, shim port env-driven — clear of 8000/8080/8897/8899/49374).
- `opencode-shim.mjs` — the full-flow copy, extended per D3 (sequential session ids; JSONL recording).
- `harness.mjs` — the agent brain (D3/D4): drives the parity API, plays the scripted agents, writes the artifact, asserts every phase, writes the evidence log, exits non-zero on any failure.

Env-driven everything (ports, workspace, repo path, live mode) — portability per the repo's conventions. No app code; no new endpoints.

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
- `POST KB-3/go` → KB-3 `in-progress`, `stage_triggered`; execute roster `KB-3 Tasks TASK-EXECUTOR` + `KB-3 Tasks TASK-EXECUTOR-REVIEWER` created; TASK-BUILDER/TASK-REVIEWER archived.
- Scripted TASK-EXECUTOR does the work — **this is where the generated code is delivered (D5)**: the proof artifact files are written into `<WS>/work/`; the todos transition `in-progress` → `complete` as each item lands (the flow's "as each item is done it must be ticked").
- **Precondition leg (negative)**: `POST KB-3/execution-complete` while any actionable todo is incomplete → **422** + `stage_action_refused`; then complete the remainder → `execution-complete` → **KB-4 Review** generated with actor **`auto`**, KB-3 closed (the auto-advance driver).
- Best-effort heartbeat leg: `POST /api/agent-runs/{id}/heartbeat` on a live run (id from the spawn event detail where exposed, else the first Active run probed) → heartbeat recorded.

**Phase 5 — Execute Review Ticket & Generate Test Ticket** (Flow module 5, including the "If no" rework branch):
- `POST KB-4/go` → execute-review roster `KB-4 Review REVIEWER-BUILDER` + `KB-4 Review REVIEWER-REVIEWER`; TASK-EXECUTOR-* archived.
- **Rework branch (the flow's "If no")**: the scripted reviewer records a FINDING — `POST KB-4/todos` with `status: record-only` (the flow: findings are record-only todos); `POST KB-4/review-outcome {outcome: "rework", summary, findings: [todo id]}` → a **rework Tasks ticket** generated (artifact seeded with the summary; every finding todo gains a lineage-linked todo — `rework_ticket_created`; the original references persist; cycle-safe graph). KB-4 Review closes.
- The rework Tasks ticket is executed: `go` → roster → todos (the lineage todo + a fix todo) complete → `execution-complete` → a second Review ticket.
- Validation leg (negative): `review-outcome {outcome: "rework"}` without findings → **422**.
- `POST <Review#2>/review-outcome {outcome: "advance"}` → **Test ticket** generated, Review#2 closed.

**Phase 6 — Execute Test Ticket & Generate Done Ticket** (Flow module 6):
- `POST <Test>/go` → `KB-x Test TEST-BUILDER` + `KB-x Test TEST-REVIEWER`; REVIEWER-* archived.
- Scripted TEST-BUILDER runs the flow's test set (the flow: "unit/integration tests PLUS a UI test") — each a todo, each verified by the harness (the (c) guarantee, performed as the test agent's work): artifact file present + content-equal (D5); `run.sh` executed → output equals the expected proof string; board endpoint renders the stage columns (the API-level UI proxy). Todos transition complete as each passes.
- **Done leg**: `POST <Test>/test-outcome {outcome: "advance"}` → the **Done ticket — born terminal** (`status: done` at birth; `ticket_created`), Test ticket closed. Validation leg (negative): `test-outcome {outcome: "rework"}` without findings → 422.
- **Chain close** (align-agent-lifecycle): assert every live roster chain-wide archived — TEST-* INCLUDED (`sub_agent_archived` for each), the lifetime owning agent archived, and every session id from the shim recording carries an archive record (OpenCode soft-archive; kanbyte archives, never destroys). herdr: hermetic mode — synthetic handles cleared; live mode — the run's workspaces closed in teardown (D6).
- **Done-terminal legs**: every action on the Done ticket refuses 409 (green-light, create-spec, go, review-outcome, test-outcome, execution-complete, PATCH, DELETE, assign-agent, reconnect/restart-session); `GET .../history` stays fully queryable (200) and carries the `db_id`.

**Phase 7 — verification & evidence** (the (c) guarantee, independent of the phases that produced it):
- Artifact contract re-checked from scratch (D5); workspace tree snapshot (nothing outside `<WS>/work` was created by agent work); event-log completeness — the full exercised vocabulary present: `ticket_created`, `human_green_light`, `stage_triggered`, `stage_action_refused` (×2 — gate + precondition), `todo_created`, `todo_status_changed`, `todo_description_updated`, `paused`, `resumed`, `message_injected`, `sub_agent_spawned`, `sub_agent_archived`, `ticket_closed`, `rework_ticket_created`; actor attribution per leg (HumanUi green light, Overseer-Agent triggers, `auto` advance).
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

`--live` boots a dedicated REAL OpenCode instance (`opencode serve` on a free port, process cwd = `<WS>/work`, credentials from env only) and points the app at it. The harness switches from scripted-agent to **supervisor**: it drives the same triggers, then POLLS to settled (tickets/todos/events reach the expected state within a timeout) instead of performing the work; verification (D5) is identical — the real agents' output is checked against the same contract. Failure behavior: the live leg REPORTS (per-phase verdicts + evidence) and exits non-zero on a genuine violation, but the GATE is the hermetic suite — the live leg is run as evidence (the owner's "run it to check the application actually works as intended"), adjudicated per run, never wired as a blocking CI requirement. Cost note documented: real LLM turns across six-plus tickets with rosters — minutes to hours depending on the node.

## D8 — no app delta + the escalation rule

The suite rides existing parity endpoints ONLY: no routes, no scopes, no events added — the parity matrix, AGENT_API endpoint surface, and the E-gate are untouched (the suite adds no API; the runbook documents which existing endpoints each phase uses). **Escalation rule**: the harness must not require kanbyte `src/` changes; if a phase reveals an app gap (e.g. a needed run listing), the builder STOPS, reports the gap, and it becomes a separate change — the suite never mutates the application it tests (guarantee a, enforced structurally here too).