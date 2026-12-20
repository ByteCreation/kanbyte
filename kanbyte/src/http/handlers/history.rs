//! History handler (Phase E-1a; task 5.1; history-and-event-log R2): the
//! ticket's event timeline + its database reference at the bottom — what
//! the History dropdown (Phase F6) renders. Events pass through the event
//! hub unchanged (append-only; the stored kind/stage strings are the
//! canonical forms).

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::application::event_log::EventLogService;
use crate::application::tickets::TicketService;
use crate::http::handlers::serializers::{event_json, ticket_json};

/// `GET /api/tickets/{reference}/history` — `{ history: { ticket, database_id, events } }`.
/// 404 for an unknown ticket; Done tickets stay fully queryable (their
/// history is exactly what the Done card's database reference is for).
pub async fn show(Params(reference): Params<String>) -> laravel::Result<Json<Value>> {
    let ticket = TicketService::new().get(&reference).await?;
    let events = EventLogService::new().events_for(&reference).await?;
    Ok(Json(json!({
        "history": {
            "ticket": ticket_json(&ticket),
            "database_id": ticket.db_id,
            "events": events.iter().map(event_json).collect::<Vec<_>>(),
        }
    })))
}
