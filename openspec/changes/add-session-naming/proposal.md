# Proposal

## Why

The owner directs: **OpenCode session naming must be `{ref} {ticket type} {session-identifier}`** — example session names: `"K-7 Tasks TASK-EXECUTER"`, `"K-12 Test REVIEW-BUILDER"`. The owner also requires these terms to live in the GLOSSARY and be used as the vocabulary throughout the specs.

Current naming (verified): sub-agent sessions are `<REF> <ROLE-IN-CAPS> <name>` (`Roster::session_name`, domain/agent.rs:99 — e.g. "KB-7 TASK-BUILDER ivy"; GLOSSARY "Naming convention"); the owning session is `<REF> <very short title>` (`owning_session_name` + `short_title_from` — e.g. "KB-7 Auth refactor"). The new format inserts the **ticket type** between the reference and the **session identifier** (the role), and drops the free agent-name element — the owner's examples show exactly three elements.

**Vocabulary normalization (flagged)**: the owner's examples spell two roles slightly off from the canonical vocabulary — "TASK-EXECUTER" vs the canonical **TASK-EXECUTOR** (domain `display_name` + GLOSSARY Roster) and "REVIEW-BUILDER" vs **REVIEWER-BUILDER**. This change uses the canonical spellings; the example pairings ("K-12 Test REVIEW-BUILDER") are format illustrations — the stage→roster pairing is governed by `align-agent-lifecycle` (in review), not here.

## What Changes

- **Naming format (ADDED agent-integration requirement)**: every OpenCode session is named `{ref} {ticket type} {session identifier}` (single spaces): the ticket's `<REF>`; the ticket type = the ticket's stage in title case (Brief/Spec/Tasks/Review/Test/Done — the board-column vocabulary); the session identifier = the session's role in caps. Roster sessions: "K-7 Tasks TASK-EXECUTOR". The owning agent's session: identifier **KANBYTE** (the flow diagram's vocabulary for the owning agent), ticket type = the chain root's type (Brief — chains always root at Brief), fixed at acceptance (no per-stage rename churn for the lifetime agent): "K-7 Brief KANBYTE". This supersedes the `<REF> <ROLE-IN-CAPS> <name>` sub-agent convention and the `<REF> <short title>` owning convention.
- **Glossary + vocabulary discipline (owner's explicit ask)**: GLOSSARY gains add-only entries — **Ticket type**, **Session identifier**, **Session naming** (the format + supersession note); the existing "Naming convention" entry's definition stays untouched (add-only rule); the spec delta + downstream docs use the new vocabulary.
- **herdr surface follows**: tab labels ARE session names (follow automatically); the herdr agent name sanitizes from the session name per the existing constraint (`[a-z][a-z0-9_-]{0,31}`, truncated to 32, FNV-1a collision suffix — GLOSSARY "Tab-attached agent binding"); the longest roster name ("KB-7 Tasks TASK-EXECUTOR-REVIEWER" → 33-char slug) truncates via the EXISTING mechanism; the OpenCode title keeps the full name.
- **Uniqueness**: within a ticket each role spawns once per stage (the idempotency guards stand); rework loops mint a new `<REF>` — so `{ref} {type} {role}` is collision-free; the reference-seeded name pool (`roster_names`) and `short_title_from` become unused for naming (removal is the builder's discretion).

Out of scope: stage→roster pairing (`align-agent-lifecycle`); role renaming (the 11 canonical role names stand); connection headers / prompt content; the herdr slug algorithm; ticket title/description content.

## Impact

- Affected specs: `agent-integration` (ADDED: naming format + roster identifier vocabulary + herdr follow; supersedes the old naming-convention readings via new ADDED text + glossary supersession note). Stacked on `add-kanbyte-foundation`, `add-live-agent-spawn`, `align-agent-lifecycle` (overlapping code — sequencing note below).
- Affected code: `src/domain/agent.rs` (`Roster::session_name` signature/format — trait-first; `owning_session_name`), spawn wiring (`live_spawn.rs` roster/owning paths), session-name assertions across the test suite (unit/feature/herdr shim/e2e), docs. **Sequencing (owner's instruction)**: the builder works out whether this runs in parallel with `align-agent-lifecycle` (same naming functions + spawn wiring — likely queue behind it) or completes in order of current tasks. NO new endpoints/scopes/events (naming is internal; existing events carry the new names). Additive commits only.