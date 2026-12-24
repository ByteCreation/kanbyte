# Proposal: Single-Ticket Lifecycle (replace the chain model)

## Why

KanByte today runs a **chain** model: every pipeline stage is its own ticket, and
advancing the pipeline *mints a successor ticket and closes the predecessor*
(Brief→Spec→Tasks→Review→Test→Done each live on a separate `<REF>`). That was a
deliberate early choice (clean per-stage artifact versioning, rework branches, a
terminal Done), but it fights how a ticket is actually tracked:

- A piece of work scatters across 4–6 references. "Where is KB-1?" has no single
  answer — the Brief is KB-1, the Spec is KB-2, the Tasks are KB-3, and so on.
- The board shows a *trail* of cards instead of one card moving through columns.
- The lifetime agent is named off the chain root (`KB-1 Brief KANBYTE`) while the
  stage agents carry their own successor refs (`KB-2 Spec SPEC-WRITER`), so one
  ticket's work is split across refs in session names, tabs, and history.
- Rework and Brief-restart *fork* the chain (new Tasks ticket / new Brief ticket),
  deepening the scatter.

The owner's direction (2026-12-24): **one ticket, one reference, forever.** KB-1
keeps its ref through every stage; the board card moves across columns; one
lifetime agent and one `KB-1` herdr workspace house the whole lifecycle. This
change replaces the chain model with that single-ticket model — a full
replacement, not a dual mode.

## What Changes

- **Stages advance in place.** A ticket carries a current `Stage`
  (Brief→Spec→Tasks→Review→Test→Done). A stage trigger *moves the ticket to the
  next stage* instead of creating a successor. The engine's `generate_successor`
  (mint + close-predecessor + chain edges) becomes an in-place `advance_stage`.
- **One reference, one row.** KB-1's `<REF>` never changes across the lifecycle.
  Chain edges (`Generated` / `ClosedBy` / `Origin`) and the "chain root" concept
  are removed; history lives in the event log + versioned artifacts on the one
  ticket.
- **`Closed` status is dropped.** `TicketStatus` becomes
  `Pending | GreenLit | InProgress | Done | Inactive` (Done terminal). A ticket
  is never "closed by a successor" — it simply moves stage.
- **Rework steps back; Brief-restart resets.** A review/test failure moves KB-1
  *back to Tasks* (carrying finding lineage) instead of minting a rework ticket.
  The Brief action *resets KB-1 to Brief* (history preserved in events +
  versioned artifacts) instead of creating a new Brief ticket.
- **Artifacts accumulate per stage on the one ticket.** KB-1 owns one artifact
  per stage (brief, spec, task list, review, test plan, done summary), each
  versioned. The `Artifact` trait is already keyed by `(ticket_reference, stage)`,
  so this is a wiring/wording change, not a schema rebuild.
- **One lifetime agent, one workspace, stage-word naming.** The lifetime agent is
  `KB-1 KANBYTE`; stage agents are `KB-1 <Stage> <ROLE>` (e.g. `KB-1 Spec
  SPEC-WRITER`). All of a ticket's agents live in the single `KB-1` herdr
  workspace, opened at Brief and closed at Done.
- **Board is a data change, not a rendering change.** `board_columns` already
  groups by `Stage`; as the ticket's stage advances, its card moves columns on
  its own.

## Impact

- **Affected specs (this change's deltas):**
  - `ticket-lifecycle` — status lifecycle (drop `Closed`), Done-terminal, restart,
    plus a new in-place stage-progression requirement.
  - `pipeline-orchestration` — replace "stage generation closes previous ticket"
    with in-place advancement; rework cycles step back instead of forking.
  - `artifacts-and-todos` — artifacts accumulate per stage on one ticket; rework
    lineage stays on the one ticket.
  - `agent-integration` — lifetime agent, workspace, session naming, stage rosters,
    and Done-close all re-anchor from "the chain" to "the ticket".
  - `e2e-flow-suite` — full-flow coverage re-points its happy-path / rework / test-failure
    assertions from chain-close + rework-ticket-minting to single-ticket in-place
    advancement (audit H1).
  - `history-and-event-log` — drop "ticket close" + "rework-ticket creation" from the
    mandated event capture; those acts no longer exist (audit H2).
- **GLOSSARY** — `Ticket` and `Chain` are superseded (the owner's green light
  covers this supersession); stage-ticket / rework / Brief-action terms updated.
- **Code:** `pipeline.rs` (transition core), `ticket.rs` (drop `Closed`),
  session-naming + workspace + roster wiring, board serializers (data shape).
  Frontend board rendering is essentially unchanged.
- **Migration:** existing chain data (the dev DB's soft-deleted KB-1/KB-2 test
  tickets + inert runs) is test residue, not production data — the migration is
  forward-only schema + a soft note, not a data rescue.
- **Out of scope:** the D1 workspace-isolation convention, the e2e suite's
  structure (its flow assertions will be re-pointed at the single-ticket model as
  part of the tasks), and anything not touched by the chain→single-ticket swap.