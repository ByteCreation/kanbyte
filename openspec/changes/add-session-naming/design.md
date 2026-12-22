# Design

## D1 — the format

`{ref} {ticket type} {session identifier}` — three single-space-separated elements:

1. **`<REF>`** — the ticket's stable reference (GLOSSARY "unique reference"), verbatim.
2. **Ticket type** — the ticket's stage in title case: `Brief` / `Spec` / `Tasks` / `Review` / `Test` / `Done` (the `Stage` vocabulary; the board-column labels — GLOSSARY gains a "Ticket type" entry noting it is the stage vocabulary the owner's naming uses).
3. **Session identifier** — the session's role in caps: a roster session's identifier is its `SubAgentRole` display name (the 11 canonical roles: BRIEF-REVIEWER, SPEC-WRITER, SPEC-REVIEWER, TASK-BUILDER, TASK-REVIEWER, TASK-EXECUTOR, TASK-EXECUTOR-REVIEWER, REVIEWER-BUILDER, REVIEWER-REVIEWER, TEST-BUILDER, TEST-REVIEWER); the chain's owning agent's identifier is **KANBYTE** (the flow diagram's vocabulary for the owning KanByte agent).

Examples: roster — "K-7 Tasks TASK-EXECUTOR"; owning — "K-7 Brief KANBYTE".

## D2 — roster sessions: the name element drops out

`Roster::session_name(reference, role, agent_name)` becomes `{reference} {ticket type} {role display name}` — the free agent-name element (the "ivy"/"cod" pool) drops out: the owner's examples show exactly three elements. Trait-first: the signature changes (ticket type in, agent_name out) with trait tests BEFORE wiring. **Uniqueness**: within a ticket each role spawns once per stage (the existing idempotency guards stand); rework loops mint a NEW `<REF>` (the rework Tasks ticket) — so `{ref} {type} {role}` is collision-free across the chain. The reference-seeded name pool (`roster_names`, FNV-1a) and `short_title_from` become unused for naming — removal is the builder's discretion (they may stay as dead-code-free cleanup targets; the requirement fixes the format, not the cleanup).

## D3 — owning session: KANBYTE, root type, fixed

The owning agent's session is named `{root_ref} {root type} KANBYTE` — the chain root is always a Brief ticket, so the type element is `Brief`; the identifier `KANBYTE` distinguishes it from every roster role. The name is FIXED at acceptance and does NOT churn per stage — the lifetime agent (align-agent-lifecycle) keeps one identity across Brief→Done even as it receives each stage's prompt. Example: "K-7 Brief KANBYTE". **Decision flagged for the owner**: the owner's examples cover roster sessions only; the owning session's treatment (KANBYTE + root type, fixed) is this design's reading of "opencode session naming" applying to ALL sessions — an owner override (e.g. keeping a title element on the owning session) is possible but not assumed.

## D4 — herdr surface follows; slug constraint noted

Tab labels ARE the session names (`tab create --label <session_name>`) — they follow the format automatically, no change. The herdr AGENT name sanitizes from the session name per the existing documented constraint (`[a-z][a-z0-9_-]{0,31}` — lowercase, out-of-shape → `-`, truncated to 32, FNV-1a collision suffix; GLOSSARY "Tab-attached agent binding"): "KB-7 Tasks TASK-EXECUTOR-REVIEWER" slugs to 33 chars → truncates via the EXISTING mechanism; the collision suffix keeps live-agent names unique. The OpenCode session TITLE keeps the full three-element name (the owner's format is the OpenCode naming; the herdr slug is the adapter's documented derivative). No slug-algorithm change.

## D5 — supersession + vocabulary discipline (the owner's explicit ask)

Supersession, add-only: the GLOSSARY's "Naming convention" entry (`<REF> <ROLE-IN-CAPS> <name>`) and the owning `<REF> <very short title>` convention (agent-integration R1's rename reading) are superseded by the new ADDED requirement; the glossary gains "Session naming" (the format + a note that it supersedes the old "Naming convention" entry), plus "Ticket type" and "Session identifier" entries. Old entries' definitions stay untouched (add-only rule — same shape as the G4-closure precedent). The spec delta and AGENT_API.md's naming references use the new vocabulary throughout; session-name assertions across the test suite (unit/feature/herdr shim/e2e) update in the same change (the old names are test fixtures today).

## D6 — sequencing against align-agent-lifecycle (owner's instruction)

This change touches the SAME code as `align-agent-lifecycle` (in review, builder queued): `Roster::session_name` + `owning_session_name` (domain/agent.rs), the spawn wiring (`live_spawn.rs` — roster spawn + owning accept/rename), and the herdr shim tests. The owner's instruction: the builder works out whether this runs IN PARALLEL or QUEUES behind the current tasks and completes in order. Guidance: the two changes are compatible (naming is orthogonal to lifetime/closure mechanics) but overlap in files — if run in parallel, coordinate the edits to `live_spawn.rs`/`domain/agent.rs` (land one, rebase the other); queueing behind `align-agent-lifecycle` is the safe default. The lifetime agent's name (D3) must survive every stage transition (align-agent-lifecycle's R4 scenario) — the fixed-name design supports that.