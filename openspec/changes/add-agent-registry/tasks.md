# Tasks

## 1. Domain layer (trait-first — decision 13)

- [x] 1.1 `src/domain/`: `AgentRepository` trait (list/get/create/update/remove) + registry model (name, role, model pin, icon, enabled) — BEFORE any business logic
- [x] 1.2 Trait tests with an in-memory fake: CRUD round-trips, unique-name rejection, enabled filtering, unknown-name behavior

## 2. Persistence

- [x] 2.1 Migration: `agents` table + `tickets.assigned_agent` (optional text, no FK constraint — names may be removed later; assignment degrades to fallback)
- [x] 2.2 sqlite adapter implementing the domain trait; integration tests against a real test DB

## 3. Application service + events

- [x] 3.1 `AgentRegistryService`: CRUD + validation (unique name, `providerID/modelID` pin shape, icon shape) + `agent_registry_changed` emission (actor = request channel)
- [x] 3.2 Event kinds: `AgentRegistryChanged` (ticketless) + `AgentAssigned` (`{agent, previous}`) — mapping.rs BOTH directions + round-trip tests
- [x] 3.3 Settings registry: `agent.default_assigned` key (choice: registry name or unset; validated against the pool on save) + the Agents group made live (registry rows + inline add/edit/disable — thin-client pattern, reload after writes). Consuming the reserved `agent.*` namespace requires LIFTING the parse guard (settings.rs currently refuses ALL agent.* keys; the refusal tests must be updated to assert the new accepted shape)

## 4. Parity API

- [x] 4.1 Scopes: `AgentsRead` + `AgentsWrite` join `Scope`; `Scope::ALL` grows
- [x] 4.2 Routes + handlers: `GET/POST /api/agents`, `PATCH/DELETE /api/agents/{name}` (404 unknown, 422 invalid) + `POST /api/tickets/{ref}/assign-agent` (tickets:write; empty unassigns; 404 unknown agent; 409 Done) — feature tests for every branch incl. 403/404/409
- [x] 4.3 Go-time pin resolution: assigned agent's pin → `agent.default_assigned` pin → global `opencode_model` → server default (front tiers added to the existing chain; global tier + fail-soft unchanged) — unit tests for all four tiers

## 5. Web UI

- [x] 5.1 Board: Assign control (dropdown: enabled agents + "unassigned") on every non-terminal card → parity endpoint; Done cards render none; board payload carries the ticket's assigned agent + the registry icon map (single fetch)
- [x] 5.2 `AgentAvatar`: icon resolution by name from the registry map; card-level avatar renders `ticket.assigned_agent` (G4 closure); unknown/missing → documented fallback
- [x] 5.3 Settings: Agents group live per 3.3 (rows + inline edit); `npm run types:check` + `npm run check` clean on owned files

## 6. Docs + parity gates (same change — api-parity R3)

- [x] 6.1 `docs/parity-matrix.md`: rows for the five endpoints + Assign control + settings Agents group; `tests/parity_matrix_coverage.rs` updated green
- [x] 6.2 `docs/AGENT_API.md`: agents section + event-category rows (`agent_registry_changed`, `agent_assigned`)
- [x] 6.3 `docs/click-through-checklist.md`: Assign control + avatar rows; `GLOSSARY.md` ADD-ONLY (new entries: agent registry, agent pin, assigned agent — add an entry noting the registry closes gap G4; leave the existing "Assigned avatar (gap G4 fallback)" definition untouched per the add-only rule)
- [x] 6.4 `openspec validate --all --strict` green

## 7. Dual-path + browser tests

- [x] 7.1 Cargo contract legs: assign-agent (UI vs API identical state + `agent_assigned` frames, actor-only difference) + one registry CRUD path
- [x] 7.2 Playwright UI-leg: assign from the board → control reflects it → History shows the event; settings Agents group add/edit; avatar renders the assigned icon

## 8. Close-out

- [x] 8.1 Done-checklist vs the flow diagram: registry + assignment + G4 closure verified; README updated if user-facing behavior changed; full `cargo test` + Playwright green; additive commit