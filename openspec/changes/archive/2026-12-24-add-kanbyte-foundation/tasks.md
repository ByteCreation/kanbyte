# Tasks

Trait-first order per owner directive: glossary → domain traits → trait tests → persistence → services → API → UI → integration tests.

## 1. Housekeeping & scaffold

- [x] 1.1 Commit `openspec/diagrams/` (pinned source of truth) and gitignore `.$*.drawio.bkp` backups (done in 7d03137)
- [x] 1.2 Scaffold Laravel Rust app (`laravel new app --rust`); pin exact crate versions in `Cargo.lock`; configure SQLite (WAL) (done: ./kanbyte/ subdirectory via `laravel new kanbyte --rust`; repo root retains openspec/GLOSSARY/README; laravel-rust =0.4.0 exact pin in Cargo.lock; SQLite WAL via DATABASE_URL ?mode=rwc&journal_mode=wal&synchronous=normal)
- [x] 1.3 Dockerfile + per-project compose with SQLite volume; network-only exposure, no login; nginx config serving static Inertia assets + reverse proxy to the app binary (SSE proxied with buffering off) under supervisord (done: native x86_64 `docker build` green — 3 stages, 293MB; compose up smoke-tested: 14 migrations ran on the volume, supervisord spawned kanbyte(:8000)+nginx(:8080) both RUNNING, `GET /` 200 HTML, `GET /api/board` 200 JSON, static `/build/assets/*.js` 200 application/javascript, `/api/events/stream` 200 with buffering off; loopback-only bind default; arm64/QEMU is the separate A6 gate)
- [x] 1.4 Seed `GLOSSARY.md` with domain terms (done: GLOSSARY.md at repo root, seeded from spec + corrected terminology; builder maintains it per change)
- [x] 1.5 Config layer: env-driven config (ports, OpenCode endpoint, herdr path, timeouts, volume paths) + `.env.example`; arch-agnostic multi-stage Dockerfile; zero hardcoded workstation paths (done: `.env.example` carries OPENCODE_API_URL/OPENCODE_MODEL, HERDR_BIN, HEARTBEAT/STALL timeouts, ports, DATABASE_URL/APP_BASE_PATH; config struct reads them via `#[env(...)]`; Dockerfile ENV block + compose KANBYTE_-prefixed overrides are env-driven; native build green with multi-arch base images and zero `/home|/Users|adam|batoubot` matches in Dockerfile/compose/docker/)

## 2. Domain traits + trait tests (before any business logic)

- [x] 2.1 Trait `Ticket` (ref, status incl. inactive, tags, stage, db-id surfacing) + tests
- [x] 2.2 Trait `TicketChain` (generated/closed_by/origin edges, cycle-safe traversal) + tests
- [x] 2.3 Trait `Artifact` (versioned, immutable versions) + tests
- [x] 2.4 Trait `Todo` (unique id, status enum future/in-progress/complete/paused/record-only, assigned agent) + tests
- [x] 2.5 Trait `Dependency` (todo→todo, todo→ticket gating) + tests
- [x] 2.6 Trait `AgentRun` + `Roster` (owner, builder/reviewer naming, thinking fallback, herdr tab lifecycle) + tests
- [x] 2.7 Trait `EventLog` (append-only; actor channel; all capture categories) + tests
- [x] 2.8 Trait `Herdr` with stub adapter (archive/close tabs; no-op fallback) + adapter-swap test

## 3. Persistence

- [x] 3.1 Migrations + models implementing traits: tickets, ticket_edges, artifacts, artifact_versions, todos, dependencies, agent_runs, sub_agents, events
- [x] 3.2 Unique-id scheme (stable refs, never-reused todo ids) with DB constraints
- [x] 3.3 Soft-delete/restore repository methods (no hard delete)

## 4. Services

- [x] 4.1 EventLog service (append from every state mutation; actor channel)
- [x] 4.2 Pipeline engine: chain generation/closure, rework cycles (review→tasks, test→tasks/done), green-light gate, ungated auto-advance, gated stops never auto-recovered, idempotent transitions
- [x] 4.3 Artifact versioning service (append-only)
- [x] 4.4 Dependency gating resolver
- [x] 4.5 Agent integration service: OpenCode session adapter, roster spawn/naming/fallback, session rename, heartbeat writer, scheduled supervisor sweep (stall detection), automatic stall recovery (nudge → retry/regenerate carrying history), pause/resume, message injection
- [x] 4.6 Stage prompt store (DB, versioned; seeded from Flow.drawio)

## 5. API + parity

- [x] 5.1 REST/JSON endpoints covering every capability (tickets CRUD+restore, chain triggers, artifacts, todos, pause/message, history, prompts, board)
- [x] 5.2 Publish parity matrix (control → endpoint → pre-state → delta → events)
- [x] 5.3 Scoped agent tokens
- [x] 5.4 Dual-path contract tests (UI path vs API path → identical state + event shape, actor differs)
- [x] 5.5 Agent-facing MD docs: endpoints, conventions, scoped tokens, parity matrix (kept updated per change)

## 6. UI (Inertia React)

- [x] 6.1 Board view grouped by stage + tag filter
- [x] 6.2 Card anatomy (title, tags, reference/dependencies, Review link, summary, History dropdown, avatar, artifact rows with agent icons)
- [x] 6.3 Controls: Create Spec, Create Tasks, Go, Update, Brief, Green Light (pending Brief cards), delete-with-confirmation popup
- [x] 6.4 Todo popup: pause (icon swap + resume) / send-message
- [x] 6.5 Done card: no controls, database id shown
- [x] 6.6 History dropdown: event timeline + database reference
- [x] 6.7 SSE live updates wired to event stream
- [x] 6.8 Review link prompt channel (central prompt to owning agent to review/edit the ticket)

## 7. Tests & docs

- [x] 7.1 Unit tests for all services (trait tests from §2 kept green)
- [x] 7.2 Integration tests: full chain happy path, rework cycles, soft-delete/restore, stall sweep, pause/message
- [x] 7.3 GLOSSARY.md review + README architecture section
- [x] 7.4 Playwright suite: UI E2E click-throughs (incl. Green Light control) + UI-path driver for dual-path contract tests