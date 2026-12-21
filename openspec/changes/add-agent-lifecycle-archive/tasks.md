# Tasks

## 1. Event kind (additive)

- [ ] 1.1 `EventKind::OwningSessionArchived` in the domain + `mapping.rs` BOTH directions (`owning_session_archived`, ticketless-safe stage slot per the existing pattern); round-trip test

## 2. Previous-stage wiring (application layer — trait exists, no new trait method)

- [ ] 2.1 `archive_previous_stage`: for each archived sub-agent with an `opencode_session_id`, call `SessionDriver::archive_session` — idempotent (skip already-archived), fail-soft (`tracing::warn`, stage start stands); existing `SubAgentArchived` event unchanged
- [ ] 2.2 Tests with the existing in-memory `SessionDriver` fake: archive called per sub-agent session; driver failure does not fail the stage start; retried start skips already-archived (no duplicate calls/events)

## 3. Terminal wiring (single Done transition)

- [ ] 3.1 At the chain-close transition (`record_test_outcome` Advance — grep-verified the ONLY Done-generation site): soft-archive EVERY owning agent run's OpenCode session recorded for the chain's executed tickets; idempotent + fail-soft per D3/D4; one `owning_session_archived` event per archived session on that ticket's History (actor = transition actor)
- [ ] 3.2 Tests: chain close archives all owning sessions (Tasks/Review/Test as applicable) + event per session on the right History; archive failure does not fail the Done transition and remaining sessions are still attempted; retried transition does not re-archive

## 4. Docs + gates

- [ ] 4.1 `GLOSSARY.md` add-only entries (terminal archival, owning-session archival); `openspec validate --all --strict` green
- [ ] 4.2 Confirm NO parity-matrix row, NO `AGENT_API.md` change, NO route added (D7) — parity coverage test green untouched
- [ ] 4.3 Reconcile against the parallel coder's implementation (D9): the spec is authoritative; any divergence from the owner's brief (notably the D1(b) chain-wide revision) is flagged in the gate report