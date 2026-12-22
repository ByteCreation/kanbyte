# Proposal

## Why

The user asks three questions the specs never answered: **how does an agent get configured? once configured, how is an agent assigned to a ticket? how does config hold available agents & API endpoints?**

Audit of the current state:

- **Configuration**: there IS no agent configuration. Agents are ephemeral OpenCode sessions spawned at Go time (`POST /api/session` with title + the GLOBAL `opencode_model` pin). The roster is a fixed per-stage template in the domain (`StandardRoster`); nothing is user-settable per agent.
- **Assignment**: fully automatic. Go mints the owning agent run; todos carry a free-form `assigned_agent` string chosen by the executing agent; the card-level avatar renders a neutral placeholder (`AgentAvatar agent={null}`) because no identity source exists — **gap G4, still open**.
- **Available agents & endpoints**: config holds ONE endpoint (`opencode_api_url` setting + `KANBYTE_API_BASE` for the agents' callback) and ONE global model pin. There is no pool of available agents anywhere.
- The reserved extension point exists: add-settings-page D6 reserved the `agent.*` namespace + the settings Agents group for exactly this change ("G4's own change adds the identity model and fills the group"), and the OpenCode server documents `GET /api/agent` (server-side agent definitions) — kanbyte never reads it.

## What Changes

- **Agent registry (new capability surface)**: a persistent, server-side registry of named agent configurations — `name` (unique), `role` (free label, roster-style allowed), `model` (optional pin, overrides the global `opencode_model` for that agent's spawns), `icon` (avatar source — closes G4), `enabled`. SQLite table + parity CRUD endpoints `GET/POST /api/agents`, `PATCH/DELETE /api/agents/{name}` + new scopes `agents:read` / `agents:write`. Audit: ONE additive event kind `agent_registry_changed` (ticketless; `{action, name, fields}`).
- **Settings Agents group (reserved namespace consumed)**: the settings page's Agents group becomes live — the registry pool listed (name, role, model, icon, enabled) with inline add/edit/disable through the CRUD endpoints; `agent.default_assigned` joins the settings registry (optional registry name used when a ticket is unassigned at Go time).
- **Ticket assignment**: `ticket.assigned_agent` (optional registry name) + parity endpoint `POST /api/tickets/{ref}/assign-agent` (tickets:write; empty unassigns; 404 unknown agent; 409 Done) + a board **Assign control** (dropdown of enabled registry agents + "unassigned") on every non-terminal card; additive event kind `agent_assigned` (`{agent, previous}`) on the ticket History. At Go time the live spawn uses the assigned agent's model pin when present (fallback: `agent.default_assigned`'s pin, then the global `opencode_model`).
- **G4 closed**: todo-row and card-level avatars resolve the icon from the registry by `assigned_agent` name; unknown names keep the documented initials fallback; the card avatar renders the ticket's assigned agent (no longer a permanent placeholder).
- **Available agents & endpoints, documented**: the registry IS the available-agents pool; endpoint configuration stays `opencode_api_url` (+ `KANBYTE_API_BASE`). **No per-agent endpoints** (pushback, design D4): one kanbyte node talks to one OpenCode server; per-agent endpoints would be multi-node routing — a follow-up if ever needed. The server's own `GET /api/agent` definitions stay outside kanbyte's state (kanbyte's registry is its own; the server agent list is not kanbyte's source of truth).

Out of scope: per-agent endpoints/multi-node routing; validating todo `assigned_agent` against the registry (it stays free-form — the registry enriches it, existing agent behavior must not break); roster-template changes (the fixed per-stage roster stays); agent CRUD UI beyond the settings group (a dedicated /agents page is a follow-up if the pool outgrows settings); kanbyte never calls the server's agent endpoints (no LLM logic — orchestration only).

## Impact

- Affected specs: `agent-integration` (ADDED: registry, assignment, G4 closure), `board-ui` (ADDED: Assign control, card avatar), `settings` surface consumed (Agents group live). Stacked on `add-kanbyte-foundation`, `add-live-agent-spawn`, `add-settings-page`, `fix-board-control-gaps`.
- Affected code (trait-first): domain `AgentRepository` trait + trait tests; sqlite adapter + migration (`agents` table, `tickets.assigned_agent`); application `AgentRegistryService` (resolution, events); routes/handlers + scope vocabulary (`agents:read`/`agents:write`); settings registry gains `agent.default_assigned` + the Agents group; pipeline Go reads the assignment for the model pin; parity matrix rows + dual-path legs; AGENT_API.md + GLOSSARY add-only. Additive commits only.