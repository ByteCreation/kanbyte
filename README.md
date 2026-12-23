# kanbyte

**An agent-driven Kanban organizer: tickets move through a supervised Brief → Spec → Tasks → Review → Test → Done pipeline, where AI agents do the producing and executing, and humans supervise from a web board — seeing exactly what the agents see.**

> **Status:** specification complete and design-reviewed (see [`openspec/`](openspec/)); implementation in progress. The diagrams below are the pinned design source of truth.

---

## What kanbyte is

kanbyte is a work-organizer for teams of humans and AI coding agents. Every piece of work is a **ticket**. A ticket travels a pipeline of stages; each stage is itself a ticket in a chain, produced and executed by a **KanByte agent** running in [OpenCode](https://opencode.ai), while a human watches and steers from the **Web UI** (board) or drives the same state through the **API** as an **Overseer Agent**.

The core promise: **there is one state, two doors.** Every capability in the UI is an API endpoint, and every endpoint is a UI control — agents and humans read and write the same resources, and the full history of every ticket is recorded in an append-only event log.

## The pipeline

A ticket is born as a **Brief**. From there the chain advances (some steps gated by a human):

```mermaid
flowchart LR
    B[Brief] -->|human green light + Create Spec| S[Spec]
    S -->|Create Tasks| T[Tasks]
    T -->|Go: execute| R[Review]
    R -->|pass| TE[Test]
    R -->|fail: rework| T2[Tasks + findings]
    TE -->|all tests pass| D[Done]
    TE -->|fail: rework| T3[Tasks + gaps]
    T2 --> R
    T3 --> R
```

- **Brief** — the opening ticket; the human reviews it and gives the **green light** (the only human gate before work begins).
- **Spec** — generated from the brief; `Create Tasks` turns it into work items.
- **Tasks** — the executable to-do list; `Go` starts execution by the owning agent.
- **Review** — an agent reviews the executed work; failures spawn a new Tasks ticket carrying the findings.
- **Test** — unit, integration and UI tests; failures likewise spawn rework; passing tests close the chain at **Done**.
- **Done** — terminal; the card shows the ticket's database id for history lookup. No controls remain.

Generating a stage's ticket closes the previous one; the chain may loop (rework) but never loses data — every todo keeps a globally unique id across the whole history.

## The board

Each card shows its stage, title, agent-generated tags, references/dependencies, a truncated summary, its artifact rows (tasks/reviews/tests with the assigned agent's icon and their descriptions), the assigned agent's avatar + name (resolved from the agent registry — Settings manages it), a History dropdown, and the controls for its stage:

![Card states: Brief, Spec, Tasks, Review, Test, Done](openspec/diagrams/overall.drawio.png)

| Stage | Controls |
|---|---|
| Brief | **Green Light** (human gate), **Create Spec**, delete (with confirmation) |
| Spec | **Create Tasks**, delete |
| Tasks / Review / Test | **Go** (execute), **Update** (prompt the executing agent), **Brief** (restart from learnings), delete |
| any card | **Assign** (pick a registry agent, or unassign), **Review link** (prompt the agent to review/edit), **History**, per-todo **pause / send-message** |
| Done | none — database id shown instead |

Deleting is soft (`inactive` status) behind a confirmation popup, and an agent can restore accidental deletions. In-progress todos can be **paused** (icon swaps; press again to resume) or sent a **prompt message** mid-flight. The board header carries a **light/dark theme toggle** — the choice persists across reloads and defaults to the OS preference when unset.

## The flow, end to end

The full stage flow — triggers, agent prompts, failure behaviour and rework branches — is pinned in:

![End-to-end flow](openspec/diagrams/Flow.drawio.png)

In text form:

1. **Create** — a human (or agent) starts a KanByte agent in OpenCode; the human writes a prompt and a Brief ticket is created with title, unique reference, description, tags, references and dependencies.
2. **Green light** — the human reviews the Brief; the gate event releases the pipeline.
3. **Spec → Tasks** — `Create Spec` / `Create Tasks` prompt the owning agent; each generated ticket closes its predecessor.
4. **Execute & review** — `Go` runs the Tasks; the owning agent spawns a builder + reviewer roster (`<REF> <ROLE-IN-CAPS> <name>`, e.g. `KB-12 TASK-BUILDER`), iterates until the reviewer signs off, archives the previous roster's tabs, and creates the next ticket. The ticket's agent tabs group inside a herdr **workspace** labeled with the ticket reference — created on the ticket's first spawn, reused by every later one, never closed by kanbyte (closure is a manual herdr operation).
5. **Review / Test** — same pattern; rework loops carry findings/gaps into new Tasks tickets.
6. **Done** — chain closes; data preserved; db id surfaced.

Throughout: a **supervisor sweep** heartbeats every run, detects stalls, and *recovers them automatically* (nudge → retry/regenerate carrying history) — gated stops are the only things that wait.

## How to use it

- **As a human:** open the board in a browser, watch cards advance, press the controls above, use History to see everything that happened, manage the agent registry (names, roles, model pins, icons; plus the default assigned agent) and the appearance/runtime settings from **Settings** — a sectioned page (Appearance / Agent runtime / Agents / Developer panes) with draft-then-save edits — and query the database by id when you need the raw truth.
- **As an agent / Overseer:** authenticate with a scoped token and drive the same API (`POST /api/tickets`, stage triggers, todo creation + status updates, heartbeats…). The agent-facing docs ([`kanbyte/docs/AGENT_API.md`](kanbyte/docs/AGENT_API.md), built with the API) teach the conventions; the [parity matrix](kanbyte/docs/parity-matrix.md) maps every control to its endpoint.

### Running it

- **Development:** from `kanbyte/`, `cargo run` (or `laravel dev`) — the app serves on `http://127.0.0.1:8000` from the gitignored `.env` (copy `.env.example` if you don't have one; placeholders only — real secrets come from the environment or gitignored config, never committed). `GET /` renders the board: the board IS the application's view.
- **Container:** `docker compose up -d --build` serves the nginx-fronted app on `http://127.0.0.1:8080`. Every host-specific value is env-driven; the full procedure — including the deploy-to-a-different-host steps and the arch-agnostic build — is in [`kanbyte/docs/DEPLOYMENT.md`](kanbyte/docs/DEPLOYMENT.md).
- **Tests:** `cargo test --all` (unit + integration); the Playwright browser suite lives in `kanbyte/e2e/`.

## Architecture

Built per design decision 13 — trait-first, one state, two doors:

- **Stack:** Laravel for Rust **0.4.0** (exact-pinned in `Cargo.lock`; Axum/Tokio, single binary) — **frontend:** Inertia React + TypeScript + Tailwind (Vite Plus); **database:** SQLite (WAL) on a portable volume.
- **Module layout** (`kanbyte/src/`; the dependency direction never inverts): `domain/` (the traits + contract tests) → `application/` (the services: pipeline engine, event hub, artifact versioning, dependency gating, agent integration + supervision, stage prompts) → `http/` (API handlers + scoped-token middleware) → `resources/js/` (the Inertia React board — a thin client over the parity endpoints); `infra/` adapters (`sqlite`, `opencode`, `herdr`, `sse`) implement the domain traits only.
- **Packaging:** one Docker container per project — nginx front (static assets + reverse proxy + SSE), app binary and scheduler under supervisord. Network-only exposure, single user, no login.
- **State:** current-state tables + an append-only **event log** (every trigger, version, pause, recovery, close, with actor: `human-UI`, `Overseer-Agent`, `KanByte agent`, `auto`).
- **Design discipline:** trait-first domain model with contract tests, unit/integration tests, dual-path contract tests (UI path vs API path must produce identical state), and a Playwright browser suite over the served app.
- **Portability:** every host-specific value is env-driven; the image is arch-agnostic and runs on any Docker-capable host — no laptop lock-in.

## Where things live

| Path | What |
|---|---|
| [`kanbyte/`](kanbyte/) | the application: Laravel-for-Rust backend (`src/`) + Inertia React frontend (`resources/js/`), tests (`tests/`, `e2e/`), container packaging (`Dockerfile`, `docker/`, `docker-compose.yml`) |
| [`openspec/changes/add-kanbyte-foundation/`](openspec/changes/add-kanbyte-foundation/) | the approved spec: proposal, 8 capability specs, design, tasks |
| [`openspec/diagrams/`](openspec/diagrams/) | pinned wireframes (XML source of truth + PNG renders) |
| [`GLOSSARY.md`](GLOSSARY.md) | the domain glossary (kept current with every rename) |
| [`kanbyte/docs/`](kanbyte/docs/) | `AGENT_API.md` (agent-facing API docs), `parity-matrix.md` (control ↔ endpoint matrix), `DEPLOYMENT.md` (container deployment + second-host procedure), `click-through-checklist.md` (board UI verification) |

---

*kanbyte is spec-first: nothing is built that isn't in the spec, and nothing ships that isn't tested.*