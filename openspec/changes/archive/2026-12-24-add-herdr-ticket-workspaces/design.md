# Design

## D1 — the ticket reference is the workspace label

The workspace label is the ticket reference verbatim (`KB-7`) — the grouping key the owner named. References are unique per ticket, so the label is unambiguous; a title suffix would be redundant (tab labels already carry `<REF> <short title>`). One workspace per ticket, created on the ticket's FIRST tab-opening spawn (`accept_ticket` — the first step of the Go sequence) and reused by every later TAB-OPENING spawn of that ticket (roster sub-agents via `spawn_roster`, and any future path that opens tabs). The app's complete tab-opening surface is `accept_ticket` + `spawn_roster` (verified). Stall recovery is OpenCode-only today — `create_regenerated_run` does create_session + send_prompt + a run record, NO herdr tab (nothing to group); a ticket re-Go'd after recovery reuses the workspace by label. Tickets that never Go have no workspace — correct: no sessions to group.

## D2 — trait-first: `ensure_workspace` + workspace-aware tab open

The `Herdr` trait (domain/herdr.rs — the swappable port, foundation design 7/13) gains:

- `HerdrWorkspaceId` — a domain id type mirroring `HerdrTabId` (opaque u64 handle; the real adapter maps it to the herdr workspace string `wN`).
- `ensure_workspace(&mut self, ticket_ref: &str) -> HerdrWorkspaceId` — idempotent per ticket: resolve-or-create.
- Tab opening becomes workspace-aware (`open_tab_in_workspace(workspace, session_name, session_id)` or an extended `open_tab` — implementation's choice; the trait fixes the behavior, not the signature).

Trait tests (BEFORE logic, decision 13): ensure_workspace is idempotent per reference (one workspace per ticket, stable handle); distinct tickets get distinct workspaces; the workspace-aware open records workspace + session identity; the stub records everything for assertions.

## D3 — real adapter: label resolution, create-on-miss, cache

`RealHerdr` implements `ensure_workspace`:

1. Instance cache hit (ticket_ref → workspace id) → return.
2. `herdr workspace list` → match `label == ticket_ref` → cache + return (this is what makes it survive kanbyte restarts with NO kanbyte-side state — herdr holds the truth, kanbyte derives).
3. Miss → `herdr workspace create --label <ref> --no-focus` → read `/result/workspace/workspace_id` → cache + return.

Tab open adds `--workspace <id>` to the existing `tab create --label <name> --no-focus`. Herdr's workspace create auto-adds a root tab (verified: probe `w9:t1`) — kanbyte leaves it alone (herdr's own; kanbyte manages only its session tabs).

**Degradation ladder (fail-soft, foundation decision 7):** workspace list fails → try create; create fails → open the tab WITHOUT `--workspace` (default workspace) + warn — the app stays runnable and spawns still happen; herdr entirely absent → today's synthetic-handle behavior. A user RENAMED workspace breaks label matching → lookup misses → a fresh workspace is created (the old one keeps its orphaned tabs; documented degradation, not an error).

## D4 — lifecycle: kanbyte never closes workspaces (pushback on auto-close)

Kanbyte closes SUB-AGENT tabs on stage advance / archival (existing behavior; the lifecycle-archive change owns owning-session archival) — unchanged. The ticket's WORKSPACE is never closed by kanbyte, including at Done. Rationale: the workspace is the owner's organizational unit — the thing that lets them "find the correct agent" by ticket; auto-closing at Done would destroy the grouping at exactly the moment the owner may want to look back at who worked on the ticket. Empty workspaces (tabs closed, sessions archived) are harmless and serve as the ticket's herdr-side record. Closing a workspace is a manual `herdr workspace close <id>` — the user's operation, not kanbyte's.

## D5 — no API surface, no kanbyte state, portability untouched

herdr placement is INFRASTRUCTURE: no new endpoints, scopes, events, or parity rows; the parity matrix and E-gate coverage test are untouched (no route delta). Workspace resolution is derived from the ticket reference via herdr's own state — kanbyte stores no workspace ids (a fresh DB loses nothing: the next spawn re-resolves by label; the grouping is reproducible from ticket data alone). Host portability unchanged: the herdr path stays env-driven (`HERDR_BIN`); no new config keys (workspace creation rides the existing `live_spawn` gate + herdr availability — no new gate).

## D6 — interactions (all orthogonal)

- **Tab-binding fix (745de7d, landed)**: `agent start <name> --kind opencode --pane <pane> -- --session <id>` binds an agent to its OpenCode session within a pane; the workspace is WHERE the tab lives. Orthogonal — rebase note for the builder, no conflict.
- **add-agent-registry**: assignment/avatars are kanbyte-side; the workspace is herdr-side. No interaction (an assigned agent's tabs still group by TICKET, not by agent).
- **add-agent-lifecycle-archive**: archival closes tabs (existing); workspaces survive (D4).
- **add-live-agent-spawn**: workspace creation rides inside the existing Go sequence (accept → roster); the spawn gate and fail-soft contract are unchanged — a workspace failure degrades per D3, never fails the Go request.
- **Flow diagram**: mentions herdr in KanByte-agent module PROSE only ("Add this review agent to herdr session", "close its tab in herdr"); there is NO structural workspace/tab layer, and the prose remains accurate under ticket grouping (tabs are still added to/closed in herdr — now inside the ticket workspace). No diagram delta; the pinned XML stays untouched.