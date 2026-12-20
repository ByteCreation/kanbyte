# Proposal

## Why

kanbyte is an agent-driven Kanban organizer: work items (tickets) progress through a Brief → Spec → Tasks → Review → Test → Done pipeline in which KanByte agents (running in OpenCode) produce and execute each stage while a human supervises from a board UI. The wireframes (`openspec/diagrams/`) define the card states and the stage flow, but the application design is unspecified: there is no data model that records a ticket's full history, no API that lets agents and humans see and change the same state, and no behavioral spec for the UI controls. Without that foundation, implementation would guess at the persistence and contract layers that everything else depends on.

## What Changes

- Establish the kanbyte application as a greenfield full-stack app: **Laravel Rust** backend (pinned 0.x), **Inertia React** frontend, **SQLite** database, packaged as **one Docker container per project**, single user, no login (security via network access).
- Introduce the ticket lifecycle: tickets are created (via OpenCode/agent or API), carry tags (agent-generated), references and dependencies, are **soft-deleted** (`inactive` status so an agent can restore accidental deletions), and terminate at Done with the DB id surfaced for history lookup.
- Introduce the pipeline: each stage is itself a ticket in a chain; generating the next stage's ticket closes the previous one; rework cycles (a review or test failure spawns a new Tasks ticket carrying the findings); a single human green-light gate; restart-from-learnings via `Brief` at any point. Ungated stages auto-advance until a gate or completion; stalled agent runs are recovered automatically (nudge/prompt, retry, regenerate) so work never sits idle.
- Introduce versioned artifacts and todos with globally unique, non-repeating identifiers that survive every stage, with item-level dependencies (todos within tasks gate each other; tickets gate tickets).
- Introduce an append-only event log as the single source of truth for History: every transition, artifact version, prompt edit, pause/resume, injected message, failure and retry is recorded.
- Introduce the API-parity rule: every UI capability is exposed as a REST/JSON API; agents and humans read and write the same resources with scoped tokens.
- Introduce agent integration: KanByte agent runs per stage ticket with DB-stored, versioned stage prompts; an owning agent per ticket that spawns a builder/reviewer sub-agent roster with a naming convention, thinking-level request and fallback, and herdr tab lifecycle (archive/close on stage advance); heartbeat + supervisor sweep so stalled runs are detected and surfaced instead of silently hanging; pause/resume and message injection per todo.
- Introduce agent-facing documentation: in-repo MD files teaching agents how to use the application (API conventions, endpoints, parity matrix), maintained with every change.
- Introduce platform practices: modular trait-first design (domain traits → trait tests → business logic), unit + integration tests, and a maintained domain glossary.

## Capabilities

### New Capabilities

- `ticket-lifecycle`: ticket creation, stages, soft-delete/restore, Done terminal state with DB id surfacing, restart via Brief.
- `pipeline-orchestration`: stage-ticket chain, closure of previous tickets, go-back branches, failure/retry semantics, human green-light gates.
- `artifacts-and-todos`: versioned per-stage artifacts; todos/tests with unique ids, status lifecycle (future/in-progress/complete/paused), item-level and cross-ticket dependencies.
- `history-and-event-log`: append-only event capture of everything that happens to a ticket; History view incl. DB reference for lookups.
- `api-parity`: REST/JSON API covering every UI capability; scoped agent credentials; identical visibility for agents and humans.
- `board-ui`: board/card views and the exact behavior of every control (Create Spec, Create Tasks, Go, Update, Brief, delete-with-confirmation, History, todo pause/message popups, no-controls Done card, tag filtering).
- `agent-integration`: OpenCode runs per stage ticket, versioned stage prompts, heartbeat + supervisor sweep, pause/resume, prompt injection.
- `platform-and-testing`: stack pinning (Laravel Rust, Inertia React, SQLite), per-project Docker packaging, trait-first modular architecture, test strategy, maintained domain glossary.

### Modified Capabilities

(none — greenfield project)

## Impact

- New codebase (no existing code affected). New dependencies: `laravel-rust` 0.x crates (breaking changes expected between minors — pin exact versions), Inertia React, SQLite driver.
- New runtime: one Docker container per project (nginx front + Laravel Rust binary under a supervisor); SQLite file volume; network-only security boundary.
- External system: OpenCode (agent runtime and ticket entry point) — integration via its sessions/API; stage prompts seeded from `openspec/diagrams/Flow.drawio` (XML source of truth).