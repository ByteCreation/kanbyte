//! Board handler (Phase E-1a; task 5.1; board-ui R1): the stage-grouped
//! ticket view with the agent-generated tag filter. Inactive (soft-deleted)
//! tickets never appear on the board; Done cards carry their `db_id` for
//! history lookup (ticket-lifecycle R6 — present on every ticket resource).

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::application::tickets::TicketService;
use crate::http::handlers::serializers::board_columns;

/// Board query filters (board-ui R1): the optional exact tag filter. Shared
/// with the web Board page handler (Phase F-1) so the page's `?tag=` filter
/// and the API's are the same query surface.
#[laravel::query]
pub struct BoardFilters {
    pub tag: Option<String>,
}

/// `GET /api/board[?tag=…]` — `{ board: [ { stage, tickets }, … ] }`, one
/// entry per pipeline stage in board order (empty columns included, so the
/// UI renders stable columns). The grouping lives in [`board_columns`],
/// shared with the web Board page handler (one assembly — design decision 9).
pub async fn index(Query(filters): Query<BoardFilters>) -> laravel::Result<Json<Value>> {
    let tickets = TicketService::new().board(filters.tag.as_deref()).await?;
    Ok(Json(json!({ "board": board_columns(&tickets) })))
}
