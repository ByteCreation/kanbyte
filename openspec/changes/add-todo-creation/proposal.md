# Proposal

## Why

The pinned Flow diagram requires the KanByte agent to populate todo items on every ticket it manages — the Tasks stage "briefs the builder agent to task out the spec … Each item on the todo list must also have a unique reference so each task to complete for this ticket can be tracked individually", and the Review/Test stages "populate the UI required fields such as … todo items and their unique references, descriptions". The data layer for this exists but is **unwired**: `TodoRepository::create` / `create_with_lineage` have zero production callers, `TodoService` has no create method, there is no HTTP endpoint, no `TodoCreated` event, and the `todos` table has no `description` column (the card's `TodoRow` renders only id + status + agent). The live-spawn change proved an agent can be spawned, think, and heartbeat — but it cannot record the tasks it produces, so the Tasks stage cannot populate a task card. This is the gap between a pipeline that *spawns* agents and one that *works*.

## What Changes

- **Migration**: add a nullable `description` text column to `todos` (forward-only; the per-item content the flow requires — the builder-generated task text, and where a blocker note can live).
- **Domain/model**: `Todo` gains `description: Option<String>`; `TodoView` + the `todo_json` serializer surface it.
- **Service**: `TodoService::create(ticket_reference, CreateTodoInput, actor)` — ensures the ticket's artifact exists (via a newly-public `ArtifactService::ensure_for`), mints a never-reused `todo_id` ULID, persists the todo (initial status `future` unless specified), and appends a `TodoCreated` event on the ticket. `TodoService::update_description(todo_id, description, actor)` for the flow's "blockers … updated on the todo item" edit path.
- **API**: `POST /api/tickets/{reference}/todos` (TodosWrite scope) — create a todo on the ticket; `PATCH /api/todos/{todo_id}` (TodosWrite scope) — update its description. Both logged as events, identical state+events to any UI caller (api-parity).
- **Event**: new `TodoCreated` kind (additive).
- **Card UI**: `TodoRow` renders the description under the todo id (light/dark aware); `types/board.ts` `TodoResource` gains `description`.
- **Docs**: `AGENT_API.md` (the two endpoints + the create/update conventions) and `GLOSSARY.md` (todo description term).

Out of scope (documented follow-ups): todo **dependencies** at creation (the dependency edges are already first-class via `DependencyRepository`; wiring creation-time dependency input is a separate concern); bulk/atomic todo-list creation (one todo per call keeps the event log faithful); todo reordering.

## Impact

- Affected specs: `artifacts-and-todos` (new todo-creation requirement), `api-parity` (the two endpoints). Stacked on `add-kanbyte-foundation` (its artifacts-and-todos spec is the base; main specs are not yet promoted).
- Affected code: new `database/migrations/*_add_description_to_todos.rs`, `src/models/todo.rs`, `src/infra/sqlite/todos.rs`, `src/application/todos.rs`, `src/application/artifacts.rs` (public `ensure_for`), `src/http/handlers/todos.rs`, `src/routes/api.rs`, `src/domain/event_log.rs`, `src/http/handlers/serializers.rs`, `resources/js/types/board.ts`, `resources/js/components/board/TodoRow.tsx`, tests, `docs/AGENT_API.md`, `GLOSSARY.md`.