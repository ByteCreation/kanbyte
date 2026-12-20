# Design

## Context

Greenfield project. The wireframes (`openspec/diagrams/overall.drawio`, `Flow.drawio`) and the owner's answers (stack: Laravel Rust + Inertia React + SQLite, Docker-per-project, single user; controls: Go/Update/Brief/Create Spec/Create Tasks/delete-with-confirmation/todo pause-message; history must be complete) define behavior; the reviewer's R1–R7 corrected the model (cyclic ticket chain, sub-agent/herdr roster, no diagram-backed failure states). See `proposal.md` for motivation.

## Goals / Non-Goals

**Goals:**

- A persistence + API foundation where every observable UI behavior has an API and a logged event.
- A domain model that survives rework cycles and accidental deletion without data loss.
- Trait-first modularity so the framework (0.x, churning) and external tools (OpenCode, herdr) sit behind stable contracts.

**Non-Goals:**

- Multi-user auth, roles, or internet exposure (network-level security only).
- Failure/retry beyond automatic stall recovery (automatic recovery IS in scope; see Resolved owner decisions).
- Project-specific UI rules (kanbyte is project-agnostic; one container per project).
- Implementing the agents themselves — kanbyte orchestrates OpenCode sessions; it does not contain the LLM.

## Decisions

1. **Backend: Laravel Rust, pinned exact 0.x versions.** Owner's choice; official framework giving Laravel-shaped DX (routes, typed ORM, migrations, queues, scheduled tasks) in one binary. Alternatives: Laravel PHP (safer ecosystem), Laravel Go. 0.x churn mitigated by `Cargo.lock` pinning and by isolating framework usage behind domain traits.
2. **Database: SQLite with WAL.** Owner's choice. Single user + single container per project makes SQLite's concurrency model adequate; WAL allows concurrent readers with a single writer queue. Alternative: Postgres (framework default) — rejected for zero-config packaging; the schema stays portable if ever needed.
3. **Frontend: Inertia React.** Owner's choice; native templates rejected (no component ecosystem for the board's interactive controls).
4. **Live updates: SSE from the API.** Single-user, single-container app: server-sent events over the same API are the simplest reliable push; the framework's broadcasting/WebSockets can replace it later behind the same event interface. Polling rejected (latency + load).
5. **State + history: current-state tables + append-only event log.** Tickets/artifacts/todos/runs are current state; `event_log` is append-only and is the source for History and for audits. Lineage as explicit edge tables: ticket edges (origin / generated / closed_by) and dependency edges (todo→todo, todo→ticket). Pure event sourcing rejected for v1 (query complexity); snapshot-only rejected (loses the audit trail the owner requires).
6. **Identity: stable human-readable ticket reference + globally unique todo ids.** References are stable across the chain (used in session names, card display, DB lookup on Done); todo ids are unique, never reused, preserved across versions so rework lineage is traceable.
7. **Orchestration: owning KanByte agent + roster behind traits.** Per stage ticket an owning KanByte agent (paired through history, renames its session to reference + short title) spawns builder (default thinking) + reviewer (high thinking "if available", fallback recorded) named `<REF> <ROLE-IN-CAPS> <name>` (BRIEF-REVIEWER; SPEC-WRITER/SPEC-REVIEWER; TASK-BUILDER/TASK-REVIEWER; TASK-EXECUTOR/TASK-EXECUTOR-REVIEWER; REVIEWER-BUILDER/REVIEWER-REVIEWER; TEST-BUILDER/TEST-REVIEWER), in a herdr session; previous-stage sub-agents archived and their herdr tabs closed on advance. Triggers arrive as Web UI buttons (prompt to the owning agent) or via the Overseer Agent through the API. `herdr` is an in-scope dependency isolated behind the swappable `Herdr` trait (stub keeps the app runnable without it).
8. **Supervision: heartbeat + scheduled sweep + idempotent transitions.** Runs heartbeat via API; an in-app scheduled task marks silent runs stalled and surfaces them on the card; all transitions idempotent so retries never duplicate artifacts. External pollers rejected; agent-callback-only rejected (crashes lose the callback).
9. **Parity as engineering practice, not aspiration.** A parity matrix (control → endpoint → pre-state → delta → events) lives in the repo; dual-path contract tests assert UI and API produce identical state + event shape (actor differs). UI is a thin client over the API.
10. **Serving: nginx in front of the app binary (owner preference).** Each project container runs nginx as the front listener: it serves the built Inertia React static assets directly from disk and reverse-proxies all dynamic requests to the Laravel Rust binary on localhost. nginx and the binary share one container under a lightweight supervisor (supervisord) so the "one container per project" rule holds. SSE streams are proxied with buffering disabled; network-only exposure is preserved (no TLS termination in-container). Alternative considered: the Rust binary serving everything — rejected; owner prefers nginx and uniform static caching/proxying across projects.
11. **Test tooling per layer.** Rust trait/unit/integration/contract tests run via `cargo test` against SQLite; the dual-path contract tests compare the API path (cargo integration tests) with the UI path (Playwright driving the nginx-served app), asserting identical state + event shape via the API with only the actor differing; UI E2E click-throughs also via Playwright. The unit/integration/UI tests kanbyte's agents generate for a target project are a separate concern owned by that project's Todos.
12. **Host portability — no laptop lock-in.** All host-specific values (listen port, OpenCode endpoint, herdr binary path, timeouts, volume paths) come from env/config; multi-stage arch-agnostic Dockerfile; portable SQLite volume. The app must run in any Docker-capable environment (dev laptop, server, CI), not just the development workstation. Alternative rejected: baked-in local paths/endpoints (breaks other target environments).
13. **DDD discipline: trait-first + maintained glossary.** Domain traits and their tests are written before business logic; `GLOSSARY.md` at repo root is updated in the same change that renames terms. Module boundaries: domain (traits) → application (services) → api → ui; infra adapters (sqlite, opencode, herdr, sse) only implement domain traits.

## Risks / Trade-offs

- **Laravel Rust 0.x breaking changes** → pin exact versions in `Cargo.lock`; trait isolation limits blast radius; budget for minor-version upgrades.
- **herdr is an external tool** → trait + stub keeps core testable; sign-off iteration still works without tabs.
- **Agent non-determinism / crashes** → supervisor sweep, idempotent transitions, reviewer sign-off iterations; stalls are surfaced, not silent.
- **SQLite write contention** → WAL + single-writer queue; acceptable at single-user scale.
- **Diagram/source drift** → diagrams committed to git as the pinned version; XML is the source of truth over PNG renders.

## Migration Plan

Greenfield — no migration. Deployment: Docker container per project with a SQLite volume; backup = volume snapshot; rollback = redeploy pinned image.

## Resolved owner decisions

- **Failure/retry:** in scope. Recovery is automatic: detect stall → nudge with a prompt → retry or regenerate the AgentRun carrying history → log every attempt. Gated stops are never auto-recovered. Waiting idle is unacceptable.
- **Gates vs auto-advance:** the gate set is explicit — the human green-light gate and the terminal Done state; all other completed stages auto-trigger the next action until a gate or completion, logged with actor `auto`. Rework cycles (review-fail / test-fail → new Tasks ticket) are built-in flow, not gates.
- **Test-fail rework skips Review:** the Flow's Either branch (Tasks Ticket Generated, Test Ticket Closed) is a built-in flow outcome, not a gate; a test failure regenerates a Tasks ticket directly, carrying finding lineage.
- **Review link:** a central prompt channel to the owning agent to review/edit the ticket.
- **herdr:** in-scope dependency, isolated behind the `Herdr` trait so adapters can be swapped/added later.
- **Thinking fallback:** best-available level, confirmed.
- **Pause/message + agent API:** parity rule stands; the API agents use is a first-class surface, accompanied by in-repo MD documentation for agents.

## Known deviations

- Flow.drawio lane-6 label "Once Test execution has been triggered the Review ticket is marked as in progress" is a diagram typo: Review is already closed when Test is generated, and per ticket-lifecycle R2 the TEST ticket is marked in-progress. Implementation follows the spec; the diagram stays pinned as-is (standing condition).