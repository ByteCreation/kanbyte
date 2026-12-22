# Tasks

## 1. Domain layer (trait-first — decision 13)

- [ ] 1.1 `src/domain/agent.rs`: `Roster::session_name` → `{reference} {ticket type} {role display name}` (signature: ticket type in, agent_name out) + trait tests for the format across all 11 roles; `owning_session_name` → `{reference} {ticket type} KANBYTE` + tests (root type fixed; no per-stage churn)
- [ ] 1.2 Uniqueness test: within a ticket, `{ref} {type} {role}` is collision-free for STAGE SPAWNS (idempotent spawns; rework = new ref). REVIEWER CROSS-CHANGE NOTE: add-session-recovery's restart REUSES the run's session name intentionally (regeneration pattern) — same-name runs on a ticket after a restart are EXPECTED (design D8); the uniqueness requirement is scoped to stage spawns; kanbyte looks runs up by id/ticket-ref/role, never by name. Decide the fate of the now-unused `roster_names` pool + `short_title_from` (remove or keep — builder's discretion, no dead code left behind)

## 2. Wiring

- [ ] 2.1 Roster spawn path passes the ticket's type (stage) into `session_name`; owning accept/rename uses the new format (KANBYTE + root type); tab labels follow the session name (no label-code change); herdr slug sanitization unchanged (32-char truncation + collision suffix — existing mechanism)
- [ ] 2.2 The lifetime agent's name (align-agent-lifecycle) stays fixed across stage transitions — the new format supports it by construction (D3); no rename churn on stage prompts

## 3. Tests

- [ ] 3.1 Update session-name assertions across the suite (unit/feature/herdr shim/e2e — the old names are test fixtures today): roster names ("KB-7 Tasks TASK-BUILDER" shape), owning names ("KB-7 Brief KANBYTE" shape), herdr slug expectations (truncated forms); full `cargo test` green. REVIEWER NOTE: do an EXPLICIT grep sweep of the whole suite for old-format fixtures ("TASK-BUILDER ivy"-style three-element names, "<ref> <title>" owning names, herdr slug expectations) — cargo test green is the backstop, but the grep catches e2e/shim fixtures that compile-clean yet assert old strings

## 4. Docs + gates (the owner's vocabulary ask)

- [ ] 4.1 `GLOSSARY.md` ADD-ONLY: "Ticket type" (the stage vocabulary the naming uses: Brief/Spec/Tasks/Review/Test/Done); "Session identifier" (the role in caps; KANBYTE for the owning agent); "Session naming" (the `{ref} {ticket type} {session identifier}` format + note that it supersedes the old "Naming convention" entry — that entry's definition stays untouched)
- [ ] 4.2 `docs/AGENT_API.md`: naming references updated to the new vocabulary; confirm no API delta (no endpoints/scopes/events — existing events carry the new names); `openspec validate --all --strict` green

## 5. Close-out

- [ ] 5.1 Done-checklist: every session named in the format (roster + owning); glossary terms present; uniqueness holds; herdr labels/slugs follow; full test suite green; additive commit
- [ ] 5.2 SEQUENCING (owner's instruction): the builder works out whether this runs in parallel with `align-agent-lifecycle` or queues behind the current tasks and completes in order — the two overlap in `domain/agent.rs` + `live_spawn.rs` (spawn wiring); if parallel, land one and rebase the other; queueing behind `align-agent-lifecycle` is the safe default