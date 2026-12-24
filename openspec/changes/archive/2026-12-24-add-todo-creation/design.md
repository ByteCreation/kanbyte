# Design

## D1 — `description` is a nullable column on `todos`, not an artifact version

The flow's per-item "descriptions" are the todo's own content (the builder-generated task text; where a blocker note lives). Artifacts are whole-ticket, versioned, immutable-once-written — the wrong home for a per-todo string that changes as work progresses (a blocker update must not fork the artifact version). So `description` is a plain nullable `text` column on `todos`, added forward-only. Nullable because a todo can be minted and refined; the card renders whatever is present.

## D2 — creation ensures the ticket's artifact, then attaches the todo

`todos.artifact_id` is NOT NULL (every todo belongs to an artifact; artifacts-and-todos R1). `ArtifactService::artifact_for` already does find-or-create but is private. Expose it as `ArtifactService::ensure_for(ticket_reference, stage) -> ArtifactView` (public, same semantics). `TodoService::create` calls `ensure_for` with the ticket's stage, then `TodoRepository::create(artifact_db_id)`, then sets `description` + `assigned_agent` + initial `status` (the repository's `create` mints the ULID + `future` default; the service applies the caller's overrides in the same transaction where the input carries them, else a follow-up `set_status`/description write — implementer's choice, must be atomic with the create). The `TodoCreated` event carries the ticket reference + the new `todo_id`.

## D3 — endpoint shape: nested under the ticket for create, flat for update

- `POST /api/tickets/{reference}/todos` — create is *about the ticket* (the flow: "populate the … ticket's todo items"), so it nests under the ticket reference, mirroring the pipeline triggers (`/tickets/{ref}/go`). Body: `{ description?: string, assigned_agent?: string, status?: "future"|"in-progress" }` (all optional; default `future`). Scope: `TodosWrite`.
- `PATCH /api/todos/{todo_id}` — update is *about the todo* (its own resource, like `/todos/{id}/status`), so it's flat. Body: `{ description: string }`. Scope: `TodosWrite`. Logged as a `TodoDescriptionUpdated`-class event — reuse `TodoStatusChanged`? No: add a distinct `TodoDescriptionUpdated` kind (additive) so History distinguishes an edit from a status move. (Two new event kinds: `TodoCreated`, `TodoDescriptionUpdated`.)

## D4 — parity

Both endpoints sit under the scoped-token middleware like every route, so the UI path (none today — creation is agent-driven) and the Overseer API path produce identical state + events; only the actor differs (api-parity R1). The dual-path contract harness gains a create-todo case if it enumerates todo actions; otherwise the feature test covers the API leg and the parity matrix notes creation as agent-driven (the UI has no "add todo" control — the agent populates todos, matching the flow).

## D5 — card rendering

`TodoRow` renders `item.description` under the id (truncated, `title` tooltip for the full text, light/dark classes matching the row). Record-only / future / complete rows render it greyed like the rest of the row. `types/board.ts` `TodoResource` gains `description: string | null`.

## D6 — atomicity + ordering

Create must be atomic (artifact ensure + todo insert + event append) so a failed insert never leaves an orphan artifact-with-no-todo that breaks a later create. The repository `create` + service apply the input; wrap in one transaction (the repository already transactions internally — the service composes). Ordering of todos on a card = creation order (`todos.id` asc), which is how the builder's task list reads.