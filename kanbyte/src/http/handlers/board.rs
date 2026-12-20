//! Board handler (Phase E-1a; task 5.1; board-ui R1): the stage-grouped
//! ticket view with the agent-generated tag filter. Inactive (soft-deleted)
//! tickets never appear on the board; Done cards carry their `db_id` for
//! history lookup (ticket-lifecycle R6 — present on every ticket resource).

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::application::tickets::TicketService;
use crate::domain::Stage;
use crate::http::handlers::serializers::{stage_str, ticket_json};

/// Board query filters (board-ui R1): the optional exact tag filter.
#[laravel::query]
pub struct BoardFilters {
    tag: Option<String>,
}

/// `GET /api/board[?tag=…]` — `{ board: [ { stage, tickets }, … ] }`, one
/// entry per pipeline stage in board order (empty columns included, so the
/// UI renders stable columns).
pub async fn index(Query(filters): Query<BoardFilters>) -> laravel::Result<Json<Value>> {
    let tickets = TicketService::new().board(filters.tag.as_deref()).await?;
    const BOARD_ORDER: [Stage; 6] = [
        Stage::Brief,
        Stage::Spec,
        Stage::Tasks,
        Stage::Review,
        Stage::Test,
        Stage::Done,
    ];
    let board = BOARD_ORDER
        .into_iter()
        .map(|stage| {
            json!({
                "stage": stage_str(stage),
                "tickets": tickets
                    .iter()
                    .filter(|ticket| ticket.stage == stage)
                    .map(ticket_json)
                    .collect::<Vec<_>>(),
            })
        })
        .collect::<Vec<_>>();
    Ok(Json(json!({ "board": board })))
}
