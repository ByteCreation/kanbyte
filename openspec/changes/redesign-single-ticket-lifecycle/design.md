# Design: Single-Ticket Lifecycle

## Context

KanByte's engine (`src/application/pipeline.rs`) runs a **chain**: `generate_successor()`
mints a new ticket for the next stage, links chain edges (`Generated`, `ClosedBy`,
`Origin`), and closes the predecessor. Every stage trigger (create-spec, create-tasks,
review/test outcomes, rework, Brief-restart) routes through it. The board shows a trail
of cards; the lifetime agent and stage agents carry different refs.

This change replaces that with a **single ticket per piece of work**: one `<REF>` that
never changes, stages that advance in place, one lifetime agent, one herdr workspace.

## Goals

- One ticket, one reference, one row — KB-1 through every stage.
- Stages advance **in place**; the board card moves columns; no successor minting.
- `Closed` status dropped; `Pending | GreenLit | InProgress | Done | Inactive`.
- Rework steps the ticket **back to Tasks**; Brief-restart **resets it to Brief** —
  history preserved in the event log + versioned artifacts.
- Artifacts accumulate per stage on the one ticket (brief, spec, tasks, review, test,
  done — each versioned).
- One lifetime agent (`KB-1 KANBYTE`), stage agents (`KB-1 <Stage> <ROLE>`), all in the
  single `KB-1` herdr workspace.

## Non-Goals

- No dual-mode / no chain compat shim — full replacement.
- D1 workspace-isolation convention, e2e suite structure, and the agent registry /
  recovery / supervision machinery are untouched except where chain wording appears.
- No production data migration (greenfield; the dev DB carries only soft-deleted test
  tickets + inert runs).

## The Model

### Status × Stage (two dimensions, as today)

`Stage` (Brief→Spec→Tasks→Review→Test→Done) is the **board column** — already a
distinct enum and already what `board_columns` groups by. `TicketStatus` is the
**lifecycle gate/terminal flag**. Proposed mapping:

| Status | Meaning |
|---|---|
| `Pending` | created (Brief), or landed at a stage boundary awaiting its next gate or Go |
| `GreenLit` | green-lit, eligible for spec generation (still Brief stage) |
| `InProgress` | the current stage's execution has been started via Go (Tasks/Review/Test stages) |
| `Done` | terminal — no further action, data preserved (Done stage) |
| `Inactive` | soft-deleted (orthogonal; set from any non-Done state) |

`Closed` is removed. A ticket is never "closed by a successor"; it moves stage.

### In-place stage advancement

`generate_successor(predecessor, next_stage, …)` becomes
`advance_stage(ticket, next_stage)`: set `ticket.stage = next_stage`, emit the
stage-triggered event. No new ticket, no close, no chain edges, no chain-root
resolution. Idempotency flips from "successor already exists?" to "ticket already at
(or past) this stage?".

**Status landing rule (keeps the Go control intact):** advancement lands the ticket
`Pending` (Done lands `Done`) — *not* `InProgress`. `Go` (`start_execution`) remains the
control that marks a Tasks/Review/Test ticket `InProgress` and fires the `StageTriggered`
execution event; because advancement no longer pre-empts `InProgress`, the first Go after
each stage boundary is never swallowed by the already-InProgress no-op. This is the
faithful port of the chain model's "born Pending → Go → InProgress" semantics onto one
ticket, and the smallest-diff option.

### Rework & Brief-restart

- **Rework** (review gaps / failed tests): the ticket's stage steps **back to Tasks**,
  carrying finding lineage on the new todos. No rework ticket is minted; the Review or
  Test stage's artifact/version history stays on KB-1.
- **Brief-restart**: the ticket **resets to Brief** (`stage=Brief`, `status=Pending`).
  Everything learned is already on KB-1 (events + versioned artifacts), so the reset
  needs no "carry-over" — the chain-model's "seed a new Brief with learnings" becomes
  trivial. A fresh Brief artifact version is appended (resolved decision #3).

### Artifacts

The `Artifact` trait is already keyed by `(ticket_reference, stage)`. KB-1 accumulates
up to six artifacts (one per stage), each append-only-versioned. The only schema change
is the uniqueness constraint (see Migration). "Each stage ticket owns an artifact"
becomes "a ticket owns one artifact per stage; they accumulate as it advances."

### Agents, workspaces & naming

- **Lifetime agent** `KB-1 KANBYTE` — spawned at Brief (first spawn), one per ticket,
  survives every stage transition, archived at Done. (Drops the chain-root "Brief" from
  the name; it is simply the ticket's ref + role.)
- **Stage agents** `KB-1 <Stage> <ROLE>` — e.g. `KB-1 Spec SPEC-WRITER`,
  `KB-1 Tasks TASK-EXECUTOR`. Every stage's roster is named off the one ref.
- **Workspace** — the single `KB-1` herdr workspace houses the lifetime agent and every
  stage roster. Created at the first spawn (Brief), reused for all stages, closed at
  Done. Previous-stage rosters archive (tab closed + session soft-archived) as the next
  stage triggers — the existing archival behavior, now all within one ticket/workspace.
- **Uniqueness** — within a ticket, no two *live* sessions share a name. A rework that
  re-enters Tasks archives the outgoing Tasks roster before the new one lands, so no live
  collision (the chain model's "rework mints a new reference" no longer applies).
- **Work routing (owner directive).** Each stage's work is passed to its designated
  specialist, briefed with what it needs to do — **spec authoring → `SPEC-WRITER`**,
  **execution → the executor/builder** (`TASK-EXECUTOR` for the Tasks execute stage).
  The lifetime agent (`KB-1 KANBYTE`) owns and coordinates the ticket, but the roster
  specialists do the stage work; the builder/reviewer split holds at every stage.

### Board

`board_columns` already groups tickets into the six stage columns. As a ticket's `stage`
advances, its card moves columns with no rendering change — the trail of cards collapses
into one moving card. Pure data-shape change.

## Technical Approach

### Engine (`src/application/pipeline.rs`)

- Replace `generate_successor` with `advance_stage`; re-point every trigger
  (create-spec, create-tasks, execution-complete, review/test outcomes, trigger-review).
- `create_rework_ticket` → set stage back to Tasks (+ lineage todos), no new ticket.
- `restart_via_brief` → reset stage to Brief + Pending, no new ticket.
- Remove chain-edge writes (`Generated`/`ClosedBy`/`Origin`) and chain-root lookup.
- `existing_successor` idempotency → stage-position idempotency.

### Domain (`src/domain/ticket.rs`)

- Drop `TicketStatus::Closed`; update `is_terminal`/lifecycle tests. `Stage` unchanged.

### Schema & migration (forward-only)

1. **`artifacts`**: drop `unique(ticket_reference)`, add `unique(ticket_reference, stage)`
   — lets one ticket own one artifact per stage. Existing rows (one per ticket) stay valid.
2. **`tickets.status`**: the `enumeration` CHECK includes `closed`. Drop it via a table
   rebuild (SQLite can't alter a CHECK in place). Pre-production: no real `closed` rows to
   reconcile. *(Lighter alternative: leave the DB constraint, remove `Closed` from the Rust
   enum and stop writing it — resolved decision #4 chose the rebuild instead.)*
3. **`ticket_edges`**: stop writing chain edges; no schema change. Existing rows are inert.

### Session naming & workspaces

- Naming: lifetime `{ref} KANBYTE`; stage `{ref} {Stage} {ROLE}` — always the ticket's
  single ref. Rework reuses the ref (archive-then-respawn for uniqueness).
- Workspace: one `{ref}` workspace for the ticket's whole life; closed at Done.

## Delta Plan (this change's specs)

| Capability | Requirement | Delta |
|---|---|---|
| ticket-lifecycle | Ticket status lifecycle | **REMOVED** — chain status set (`Closed`, predecessor-marking) retired |
| ticket-lifecycle | Single-ticket status lifecycle | **ADDED** — no `Closed`; in-place stage progression on the one ref |
| ticket-lifecycle | One reference across the lifecycle | **ADDED** — KB-1's ref never changes; no successor tickets |
| ticket-lifecycle | Done is terminal and preserved | **MODIFIED** — "chain closes" → ticket reaches Done stage |
| ticket-lifecycle | Restart via Brief | **MODIFIED** — reset to Brief in place, history preserved |
| pipeline-orchestration | Stage generation closes previous ticket | **REMOVED** |
| pipeline-orchestration | Stage advancement is in place | **ADDED** — trigger moves the ticket's stage; no successor/close |
| pipeline-orchestration | Rework cycles | **MODIFIED** — step back to Tasks in place, not a new ticket |
| pipeline-orchestration | Ungated stages auto-advance | **MODIFIED** — advance stage in place (wording) |
| artifacts-and-todos | Versioned immutable artifacts | **MODIFIED** — one ticket owns one artifact per stage |
| artifacts-and-todos | Rework lineage | **MODIFIED** — lineage stays on the one stepped-back ticket |
| agent-integration | Owning agent and session naming | **MODIFIED** — one lifetime agent per ticket named `{ref} KANBYTE` (audit M2) |
| agent-integration | Session naming format | **MODIFIED** — `KB-1 KANBYTE` + `KB-1 <Stage> <ROLE>`, one ref |
| agent-integration | Lifetime ticket agent | **MODIFIED** — per ticket, not per chain |
| agent-integration | Every stage spawns its diagram roster in its group | **MODIFIED** — all rosters in the one `KB-1` workspace |
| agent-integration | Stage work routes to its designated specialist | **ADDED** — spec→SPEC-WRITER, execution→executor/builder; the lifetime agent coordinates + authors the Brief; author/reviewer split where a roster defines both |
| agent-integration | Ticket workspaces group a ticket's sessions | **MODIFIED** — one workspace houses every stage's agents |
| agent-integration | Ticket workspaces outlive ticket completion | **REMOVED** — superseded: the workspace closes at Done |
| agent-integration | Done closes every agent of the chain | **REMOVED** — chain-named; replaced by "Done closes every agent of the ticket" |
| agent-integration | Done closes every agent of the ticket | **ADDED** — close every live agent of the ticket at Done |
| agent-integration | Done removes the chain's workspaces | **REMOVED** — chain-named; replaced by "Done removes the ticket's workspace" |
| agent-integration | Done removes the ticket's workspace | **ADDED** — close the ticket's one workspace at Done |
| agent-integration | Chain close archives the owning agent sessions | **REMOVED** — chain-named; replaced by "Done archives the ticket's owning session" |
| agent-integration | Done archives the ticket's owning session | **ADDED** — archive the ticket's lifetime session at Done |
| agent-integration | Roster identifier vocabulary and uniqueness | **MODIFIED** — uniqueness among live sessions; rework archive-then-respawn |
| agent-integration | Stage triggers prompt the lifetime agent | **MODIFIED** — on the ticket, not the chain (wording) |
| agent-integration | Previous-stage sub-agent archival | **MODIFIED** — "next stage ticket" → "next stage of the ticket" (wording) |
| agent-integration | Roster spawns are idempotent per roster context | **MODIFIED** — liveness-aware guard; archived runs never block a rework respawn (audit H3) |
| e2e-flow-suite | Full-flow coverage | **MODIFIED** — happy-path / rework / test-failure assertions re-pointed at the single ticket (audit H1) |
| history-and-event-log | Append-only event capture | **MODIFIED** — drop "ticket close" + "rework-ticket creation" from the mandated events (audit H2) |

Plus a **GLOSSARY** update: `Ticket` + `Chain` superseded; stage-ticket / rework-cycle /
Brief-action / naming terms revised — and the ~12 retired-behavior terms (Pipeline engine,
Stage outcome, Ticket workspace, Session naming, Full-flow e2e suite, …) re-anchored in
place (tasks §7).

Unchanged and untouched: ticket creation, tags, soft-delete, Done-card-id, green-light
gate, gates-stop-progression, dual-channel triggers, refusal audit, todo lifecycle /
identifiers / dependencies / creation / description-edit, agent registry, assignment,
avatars, connection header, D1, recovery/reconnect/restart, supervision, prompts,
OpenAPI-only lifecycle, no-HTTP-surface wiring.

## Resolved Decisions (owner, 2026-12-24)

1. **Rework re-entry path.** A ticket that steps back to Tasks re-runs the **full forward
   path (Tasks→Review→Test)** — the quality gate holds on reworked work. ("A test failure
   skips Review" described where the failure is *recorded*, not the re-entry.)
2. **GLOSSARY mechanism.** Terms are **edited in place** (the header's "updated in the same
   change that introduces or renames a domain term"): one coherent `Ticket` definition,
   `Chain` retired.
3. **Brief-restart artifact.** The reset **appends a fresh Brief artifact version**,
   preserving the original (the append-only rule).
4. **`Closed` removal depth.** A **forward-only table-rebuild migration** drops `closed`
   from the DB status CHECK — the invariant is enforced, not just abandoned.
5. **Stage work routing (owner directive).** Each stage's work is passed to its designated
   specialist, never left with the coordinator: **spec authoring → SPEC-WRITER**,
   **execution → `TASK-EXECUTOR`** (the execute-stage specialist). The lifetime agent
   (`KB-1 KANBYTE`) owns and coordinates the ticket; the roster specialists do the stage
   work, and the builder/reviewer split holds at every stage. *(The owner's directive phrased
   execution as "the builder"; "when execution is required" maps to the execute role and the
   roster structurally assigns `TASK-EXECUTOR` to that stage, so `TASK-EXECUTOR` is pinned —
   not `TASK-BUILDER`, the tasks-authoring pair.)*
6. **Dead chain code — delete (owner-confirmed).** The unreachable Rust `TicketChain` trait,
   `ticket_edge` model, and chain infra (`ticket_chain.rs`, `sqlite/chain.rs`,
   `models/ticket_edge.rs`) are removed with their `mod` exports. The `ticket_edges` table +
   its migration stay (existing rows inert, no data loss) — only the dead Rust code is deleted.

## Risks & Mitigations

- **Blast radius.** agent-integration has 35 reqs and the chain wording is woven through
  ~12 of them. Mitigation: the delta plan above enumerates exactly which; the rest are
  wording-only or untouched.
- **Naming/uniqueness on rework.** Archive-then-respawn must be airtight so no two live
  sessions collide. Mitigation: the idempotency guard is already per-roster-context;
  rework archives the outgoing roster before the new one lands.
- **Migration on SQLite.** Table rebuild for the status CHECK. Mitigation: pre-production,
  no real data; forward-only migration + the e2e suite exercises a fresh DB.
- **Test/e2e re-pointing.** The e2e flow suite asserts the chain (KB-1→KB-2→…). Mitigation:
  re-pointed at the single-ticket model as part of the tasks; hermetic tests updated in
  lockstep.