# Design

## D1 — wiring points: both confirmed, (b) revised to cover the whole chain

**(a) `archive_previous_stage` (R4)** — confirmed as briefed. When a stage starts, each predecessor sub-agent is already archived on the herdr side (tab close, `sub_agents.archived_at`, `SubAgentArchived` event); this change adds the OpenCode side: soft-archive each sub-agent's session via `SessionDriver::archive_session` using its `agent_runs.opencode_session_id`. The existing per-sub-agent `SubAgentArchived` event remains the audit of the act (the OpenCode archive is part of the same archival, not a separately logged one).

**(b) terminal lifecycle** — the brief says "archive the OWNING agent's session when its ticket reaches DONE". Two facts force a revision: (1) each stage ticket's Go creates its OWN owning agent + session (`owning_run(ticket_reference)` is per-ticket), and (2) R4 explicitly preserves predecessor owning agents through stage advance ("The owning agent's tab and runs survive"). So a chain that ran Tasks → Review → Test leaves THREE owning sessions live; archiving only the last would still leak the lifecycle. **Revised rule**: at the single chain-close transition — `record_test_outcome` Advance, where the Done ticket is born terminal and the Test ticket closes (`pipeline.rs`; grep-verified as the ONLY Done-generation site) — soft-archive EVERY owning agent run's OpenCode session recorded for the chain's executed tickets. Flagged in the proposal for reconciliation against the parallel coder's implementation.

Chains ending in rework or brief-restart are NOT wired (out of scope): their sessions live until the chain eventually closes at Done; noted, not guessed at.

## D2 — documented OpenAPI only, re-verified live

Re-inspected the server's `/openapi.json` (Basic auth `opencode:<password>` from `~/.config/opencode/service.json`; server on the local port, read-only): `PATCH /api/session/{sessionID}` accepts a top-level `archived` property (the adapter's `{"archived": true}` matches the live schema — note: the brief said "time.archived"; the live schema is top-level, the adapter is correct). There is NO abort/stop endpoint for sessions: `/interrupt` stops the active RUN, `/background` moves the session aside — neither terminates it. `DELETE /api/session/{sessionID}` is a hard delete — kanbyte never uses it ("archives, never destroys"). Soft archive via PATCH is therefore the documented termination path, and the rule stands: session lifecycle operations use documented OpenAPI endpoints only, no CLI shortcuts. herdr CLI calls are tab/UI operations per the landed design — out of scope for this rule.

## D3 — idempotency, mirroring the herdr side

`archive_previous_stage` already skips already-archived sub-agents so retried stage starts never duplicate archival or events. The OpenCode side mirrors it: a run whose session is already archived (local record stamped, or the server reports the session archived) is skipped — no duplicate driver call, no duplicate event. Retried Done transitions likewise never re-archive.

## D4 — fail-soft doctrine (per delivery.rs contract)

An archive failure NEVER fails a committed transition: the stage start stands, the Done transition stands. Failures are logged with `tracing::warn` (session id + ticket ref + cause) and no event is emitted for the failure — the archival is a side effect of the transition, not a state change of its own (contrast: live spawn failure audits `AgentSpawnFailed` because spawn IS the transition's payload; archival is cleanup). The transition's own events (`SubAgentArchived`, ticket closure) are unaffected.

## D5 — audit: ONE additive variant, justified

`owning_session_archived` (new `EventKind`, mapping.rs both directions, canonical wire shape): detail carries the session name/id + ticket ref; recorded on the History of EACH ticket whose owning session was archived at chain close (so History tells whose agent went away and when). Previous-stage sub-agent archival reuses `SubAgentArchived` — same act, already audited, no new kind (a second kind would split one archival into two events). Actor = the transition's actor (the request channel that triggered Go / the test outcome) — consistent with every other event.

## D6 — trait boundary: no new trait method

`SessionDriver::archive_session(&mut self, &SessionId) -> Result<(), SessionDriverError>` already exists in the domain trait with an in-memory fake; the adapter implements it. Trait-first discipline is satisfied by NOT adding anything: the application service depends on the trait, the infra adapter implements only the trait — dependency direction never inverts. No domain change, no adapter change; application-layer wiring only.

## D7 — no new HTTP surface, explicitly

Internal wiring of existing transitions: no new routes, no handlers, no scopes, no UI controls. Therefore NO parity-matrix rows, NO dual-path contract legs, NO `AGENT_API.md` change (the agent-facing surface is unchanged — agents never archive sessions through kanbyte; the E-gate coverage test stays green untouched). State explicit in the tasks so the coverage check isn't accidentally "fixed".

## D8 — stacking decision: new change, not an extension of add-live-agent-spawn

`add-live-agent-spawn` is task-complete (22/22 ticked) but unarchived, and its single requirement ("Live stage-execution spawn") is about SPAWN — this change is about ARCHIVE/termination, additive behavior, not a modification of spawn semantics. Openspec rules forbid MODIFIED/RENAMED requirements while `openspec/specs/` is unpromoted, and reopening a green-lit, implemented change would muddy its review record. The established pattern (add-theme-toggle, add-settings-page) is ADDED-only stacking in a new change — followed here: new change `add-agent-lifecycle-archive` with ADDED requirements under `specs/agent-integration/`.

## D9 — parallel-implementation reconciliation

An implementation coder is already running against the owner's brief (archive at previous-stage + Done, fail-soft, idempotent, fake-driver tests). This change is the authoritative definition; where it differs from the brief (the D1(b) chain-wide revision), the difference is flagged in the proposal and must be reconciled at review — the spec wins.