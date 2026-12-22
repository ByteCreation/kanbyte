# Design

## D1 — the registry is kanbyte's own state, not the server's agent list

The OpenCode server documents `GET /api/agent` (its own agent definitions), but kanbyte's registry is independent server-side state: its own SQLite table, its own events, its own portability story (a fresh DB starts empty; nothing depends on a server's config). kanbyte never calls the server's agent endpoints — the registry's `model` pin travels the already-wired `POST /api/session` body path, and the icon is kanbyte-rendered. Trait-first: `AgentRepository` domain trait (list/get/create/update/remove) + trait tests BEFORE logic; the sqlite adapter implements the trait only.

## D2 — registry shape and the two additive event kinds

Fields: `name` (unique, the assignment key), `role` (free label), `model` (optional `providerID/modelID` pin), `icon` (optional avatar source — a glyph key or image URL, resolved client-side), `enabled` (bool), timestamps. Audit: ONE additive kind `agent_registry_changed` (ticketless system-scoped audit, detail `{action: created|updated|removed, name, fields}`) — the registry is configuration, like `config_changed`, not ticket state. Assignment gets ONE additive kind `agent_assigned` (`{agent, previous}`, on the ticket's History) — assignment IS ticket state. Two kinds, each justified by what it records; both mapped in mapping.rs both directions with round-trip tests.

## D3 — assignment: ticket-level, consumed at Go time

`tickets.assigned_agent` (optional, FK-by-name to the registry). Parity endpoint `POST /api/tickets/{ref}/assign-agent` (tickets:write; body `{agent}`; empty string = unassign; 404 unknown name; 409 on Done). At Go time the live spawn resolves the owning session's model pin in order: **ticket's assigned agent's pin → `agent.default_assigned`'s pin → the global `opencode_model` setting → server default** (the existing resolution chain gains two front tiers; the global tier and its fail-soft behavior are unchanged). Todo `assigned_agent` stays FREE-FORM (pushback in D5) — the registry enriches it (avatar + pin lookup by name) without breaking existing agents that set arbitrary names.

## D4 — no per-agent endpoints (pushback)

Config holds available agents (the registry) and ONE OpenCode endpoint (`opencode_api_url` + `KANBYTE_API_BASE` for the agents' callback). Per-agent endpoints would mean multi-node routing — a different architecture, not a config field; rejected as out of scope. The registry's `model` pin is the per-agent tuning knob that fits the single-node design.

## D5 — todo assigned_agent stays free-form (pushback)

add-todo-creation lets executing agents set `assigned_agent` to arbitrary strings; validating against the registry would 422 every todo creation while the pool is empty (or force a chicken-and-egg seed). The registry ENRICHES assignment instead: avatars resolve by name (D6), pins apply when a name matches; unknown names keep today's behavior. If the owner later wants enforcement, it is a follow-up with a migration for existing values.

## D6 — G4 closed: avatar resolution by name

`AgentAvatar` resolves the icon from the registry by `assigned_agent` name: todo rows (already carry the name) and the card level (now carries `ticket.assigned_agent` — the card avatar stops being a permanent placeholder). Unknown/missing name → the documented initials fallback (GLOSSARY "Assigned avatar (gap G4 fallback)" updated add-only: the fallback stays for unknown names; the gap itself closes). The board payload carries the ticket's assigned agent + the registry's icon map (single fetch, no N+1).

## D7 — settings integration: the reserved namespace, consumed

The settings page's Agents group (reserved by add-settings-page D6) goes live: registry rows (name, role, model, icon, enabled) with inline add/edit/disable through the CRUD endpoints — the same thin-client pattern as the rest of the page (server-resolved props, reload after writes, shared toast channel). `agent.default_assigned` joins the settings registry (choice: a registry name or unset; validated against the pool on save). The D6 reservation text is superseded by ADDED requirements; the `agent.*` namespace contract (extension point, additive groups) holds.

## D8 — parity, scopes, docs

New endpoints: `GET /api/agents` (agents:read), `POST /api/agents` + `PATCH /api/agents/{name}` + `DELETE /api/agents/{name}` (agents:write), `POST /api/tickets/{ref}/assign-agent` (tickets:write). Scope vocabulary grows by `AgentsRead`/`AgentsWrite` (`Scope::ALL` grows with them). Parity-matrix rows for all five + the Assign control + the settings Agents group; dual-path contract legs (UI vs API identical state+events, actor-only difference) for assign-agent and one registry CRUD path; AGENT_API.md section + event-category rows (`agent_registry_changed`, `agent_assigned`); click-through-checklist rows; GLOSSARY add-only (agent registry, agent pin, assigned agent). E-gate coverage test updated in the same change. kanbyte contains NO LLM logic throughout.