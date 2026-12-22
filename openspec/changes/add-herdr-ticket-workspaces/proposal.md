# Proposal

## Why

The owner's problem: kanbyte spawns many agents — one owning session per ticket plus a per-stage roster of sub-agents — and today EVERY herdr tab lands in the single default workspace. Verified live: `herdr agent list` shows agents for different tickets (`kb-18-task-builder-ivy`, `kb-18-task-reviewer-jot`, `kb-21-task-builder-cod`, `kb-21-task-reviewer-fin`) all sharing `workspace_id: w8`. A user managing many tickets and agents cannot find the right agent — everything is one undifferentiated pile.

The owner's direction: the ticket reference (e.g. `KB-7`) must become the GROUP by which all sessions relating to that ticket are placed, so the user can find an agent by its ticket.

## What herdr offers (verified against the installed CLI, 2026-12-22)

- **Workspaces are the grouping primitive** — a machine (one herdr server) hosts workspaces; hierarchy is workspace → tabs → panes → agents. `herdr workspace create --label <TEXT> --no-focus` (reply pointer `/result/workspace/workspace_id`); `herdr tab create --workspace <WORKSPACE_ID> --label <TEXT> --no-focus` places a tab INSIDE a workspace; `workspace list/get/rename/focus/close` manage them; `workspace report-metadata --source <ID> --token NAME=VALUE` carries display-only metadata.
- **Agents have NO group options of their own** (the owner's "group options under agents" hypothesis, checked): `herdr agent` offers list/get/read/send-keys/prompt/rename/focus/wait/attach/start — an agent is grouped only by the tab/workspace it lives in. Grouping is therefore done at the workspace level, which is exactly the ticket-level grouping asked for.
- **Machines are saved SSH targets** (`herdr machine`) — remote herdr servers; irrelevant to kanbyte's single-node design (out of scope).

## What Changes

- **Ticket = workspace**: when kanbyte spawns a session for a ticket (Go-time `accept_ticket`, then every roster spawn), the herdr tab is created inside a workspace LABELED with the ticket's reference (`KB-7` verbatim). The workspace is created on the ticket's FIRST tab-opening spawn and reused for every later tab-opening spawn of that ticket (roster sub-agents; the app's complete tab-opening surface is `accept_ticket` + `spawn_roster` — stall recovery is OpenCode-only today, no tab) — resolved by label via `workspace list`, so it survives kanbyte restarts with no kanbyte-side state.
- **Trait-first port extension**: the `Herdr` domain trait gains `ensure_workspace(ticket_ref) -> HerdrWorkspaceId` (new domain id type mirroring `HerdrTabId`) and a workspace-aware tab open; the real adapter implements label-resolution + create-on-miss + instance cache; the stub records handles for trait tests. All tab-opening call sites (`accept_ticket`, `spawn_roster`) pass through the ticket's workspace.
- **Lifecycle**: kanbyte NEVER closes workspaces. Tab closing on stage advance / archival (existing behavior, including the lifecycle-archive change) stays as-is; the workspace remains as the ticket's durable group. Rationale (design D4): the group IS the organization the owner asked for — auto-closing at Done would destroy it exactly when the owner may want to look back; closing is the user's manual herdr operation.
- **Graceful degradation unchanged**: herdr missing or failing → today's behavior (synthetic handles; the app runs without herdr — foundation design decision 7). Workspace-create failure falls back to a default-workspace tab + a warning.

Out of scope (with reasons): migrating existing tabs (herdr state is EXTERNAL — kanbyte does not own it; new spawns only, no migration); auto-closing workspaces at Done (D4 pushback); `workspace report-metadata` tokens (unverified what herdr's UI surfaces from them — a follow-up after verification); remote machines / multi-node; per-agent grouping (herdr has none).

## Impact

- Affected specs: `agent-integration` (ADDED: ticket-workspace placement + lifecycle; refines R2's "add to the herdr session" and is uncontradicted by R3/R4 archival). Stacked on `add-kanbyte-foundation`, `add-live-agent-spawn`, `add-agent-lifecycle-archive`.
- Affected code (trait-first): `src/domain/herdr.rs` (trait + `HerdrWorkspaceId` + trait tests), `src/infra/herdr/mod.rs` (label resolution, create-on-miss, cache, `tab create --workspace`), `src/application/agent_integration.rs` (both open-tab call sites), shim/feature tests. NO new endpoints, scopes, events, or parity rows (herdr is infrastructure; no route delta — E-gate coverage test untouched). GLOSSARY add-only (ticket workspace). Flow diagram carries no herdr layer — no diagram delta. Additive commits only; kanbyte contains NO LLM logic.