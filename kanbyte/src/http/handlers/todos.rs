//! Todo handlers (Phase E-1a; task 5.1; artifacts-and-todos R2/R3;
//! board-ui R6): list, update-status, pause, resume, send-message.
//! Record-only todos (review findings) are display-only and refuse every
//! action with 422; actions on Done tickets refuse with 409.

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::application::todos::{TodoService, parse_todo_status};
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

/// `GET /api/todos` — every todo with its owning ticket context.
pub async fn index() -> laravel::Result<Json<Value>> {
    let todos = TodoService::new().list().await?;
    Ok(Json(json!({
        "todos": todos.iter().map(todo_json).collect::<Vec<_>>(),
    })))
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
