//! Todo handlers (Phase E-1a; task 5.1; artifacts-and-todos R2/R3;
//! board-ui R6): list, update-status, pause, resume, send-message, plus the
//! add-todo-creation write path (create on a ticket, description edit).
//! Record-only todos (review findings) are display-only and refuse every
//! action with 422; actions on Done tickets refuse with 409. The description
//! edit is the one write a record-only todo accepts (Review/Test record
//! findings and blockers ON todo items).

use laravel::http::Created;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::application::todos::{CreateTodoInput, TodoListItem, TodoService, parse_todo_status};
use crate::domain::TodoStatus;
use crate::http::handlers::serializers::{todo_json, todo_status_str};
use crate::http::middleware::authenticated_actor;
use crate::infra::sqlite::todos::TodoView;

/// The compact todo resource returned by the action endpoints (the list
/// endpoint returns the full [`todo_json`] shape).
fn todo_ref_json(todo: &TodoView) -> serde_json::Value {
    json!({
        "db_id": todo.db_id,
        "id": todo.id.as_str(),
        "status": todo_status_str(todo.status),
    })
}

/// Todo status update input: the target status in its API string form
/// (`future` / `in-progress` / `complete` / `paused` / `record-only`).
#[laravel::input]
#[validate(anyone)]
pub struct UpdateStatus {
    #[validate(required)]
    pub status: String,
}

/// Send-message input (board-ui R6): the typed prompt delivered to the
/// agent executing the todo's ticket.
#[laravel::input]
#[validate(anyone)]
pub struct SendMessage {
    #[validate(required)]
    pub message: String,
}

/// Todo creation input (add-todo-creation D3): every field optional —
/// description, assigned agent, and the initial status. Creation accepts
/// `future` / `in-progress` only (the lifecycle's other statuses are
/// transitions, set through the status endpoint); the default is `future`.
#[laravel::input]
#[validate(anyone)]
pub struct CreateTodo {
    pub description: Option<String>,
    pub assigned_agent: Option<String>,
    pub status: Option<String>,
}

/// Description edit input (add-todo-creation D3): the todo's new content —
/// the flow's blocker/refinement path. Required: an empty description
/// refuses with 422 (the edit must carry text).
#[laravel::input]
#[validate(anyone)]
pub struct UpdateDescription {
    #[validate(required)]
    pub description: String,
}

/// `GET /api/todos` — every todo with its owning ticket context.
pub async fn index() -> laravel::Result<Json<Value>> {
    let todos = TodoService::new().list().await?;
    Ok(Json(json!({
        "todos": todos.iter().map(todo_json).collect::<Vec<_>>(),
    })))
}

/// `POST /api/tickets/{reference}/todos` — creates a todo on the ticket
/// (add-todo-creation D3): nested under the ticket because creation is
/// ABOUT the ticket (the flow populates the ticket's todo items). Ensures
/// the ticket's artifact, mints the never-reused id, applies the optional
/// content, logs `TodoCreated`. Agent-driven: the UI has no "add todo"
/// control. 404 unknown ticket; 409 Done; 422 inactive ticket or
/// unsupported status.
pub async fn store(
    Params(reference): Params<String>,
    Valid(input): Valid<CreateTodo>,
) -> laravel::Result<Created<Value>> {
    let actor = authenticated_actor()?;
    let status = match input.status.as_deref() {
        None => TodoStatus::Future,
        Some(value) => {
            let parsed = parse_todo_status(value)
                .ok_or_else(|| laravel::abort_with(422, format!("unknown todo status {value}")))?;
            if !matches!(parsed, TodoStatus::Future | TodoStatus::InProgress) {
                return Err(laravel::abort_with(
                    422,
                    format!("todo creation status {value} is not accepted — creation takes future or in-progress only"),
                ));
            }
            parsed
        }
    };
    let todo = TodoService::new()
        .create(
            &reference,
            CreateTodoInput {
                description: input.description,
                assigned_agent: input.assigned_agent,
                status: Some(status),
            },
            actor,
        )
        .await?;
    Ok(Created(json!({
        "todo": todo_json(&TodoListItem {
            todo,
            ticket_reference: Some(reference),
        }),
    })))
}

/// `PATCH /api/todos/{todo_id}` — the description edit (add-todo-creation
/// D3): flat, because the update is about the todo's OWN resource (like
/// `/todos/{id}/status`). The flow's "blockers … updated on the todo item"
/// path; the artifact versions are untouched (D1). Logged as
/// `TodoDescriptionUpdated`. 422 on an unknown todo.
pub async fn update(
    Params(todo_id): Params<String>,
    Valid(input): Valid<UpdateDescription>,
) -> laravel::Result<Json<Value>> {
    let actor = authenticated_actor()?;
    let todo = TodoService::new()
        .update_description(&todo_id, &input.description, actor)
        .await?;
    Ok(Json(json!({ "todo": todo_ref_json(&todo) })))
}

/// `PATCH /api/todos/{todo_id}/status` — status transition, logged as
/// `TodoStatusChanged`. 422 on record-only todos and unknown statuses.
pub async fn update_status(
    Params(todo_id): Params<String>,
    Valid(input): Valid<UpdateStatus>,
) -> laravel::Result<Json<Value>> {
    let actor = authenticated_actor()?;
    let status = parse_todo_status(&input.status)
        .ok_or_else(|| laravel::abort_with(422, format!("unknown todo status {}", input.status)))?;
    let todo = TodoService::new().update_status(&todo_id, status, actor).await?;
    Ok(Json(json!({ "todo": todo_ref_json(&todo) })))
}

/// `POST /api/todos/{todo_id}/pause` — pauses an in-progress todo (board-ui
/// R6), logged as `Paused`. 422 unless the todo is in-progress.
pub async fn pause(Params(todo_id): Params<String>) -> laravel::Result<Json<Value>> {
    let actor = authenticated_actor()?;
    let todo = TodoService::new().pause(&todo_id, actor).await?;
    Ok(Json(json!({ "todo": todo_ref_json(&todo) })))
}

/// `POST /api/todos/{todo_id}/resume` — resumes a paused todo back to
/// in-progress (board-ui R6), logged as `Resumed`. 422 unless paused.
pub async fn resume(Params(todo_id): Params<String>) -> laravel::Result<Json<Value>> {
    let actor = authenticated_actor()?;
    let todo = TodoService::new().resume(&todo_id, actor).await?;
    Ok(Json(json!({ "todo": todo_ref_json(&todo) })))
}

/// `POST /api/todos/{todo_id}/message` — the send-message channel: the typed
/// prompt is logged as `MessageInjected` for the agent executing the ticket.
/// Phase E-1b: after the event is recorded, the message is ALSO delivered to
/// the owning agent's OpenCode session when there is one to deliver to
/// (best-effort, fail-soft — [`deliver_to_todo_owner`]). 422 on record-only
/// todos.
pub async fn send_message(
    Params(todo_id): Params<String>,
    Valid(input): Valid<SendMessage>,
) -> laravel::Result<Json<Value>> {
    let actor = authenticated_actor()?;
    let todo = TodoService::new().send_message(&todo_id, &input.message, actor).await?;
    crate::application::delivery::deliver_to_todo_owner(&todo_id, &input.message).await;
    Ok(Json(json!({ "todo": todo_ref_json(&todo) })))
}
