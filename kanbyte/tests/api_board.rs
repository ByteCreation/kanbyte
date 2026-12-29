//! Phase E-1a gate — board + history endpoints (task 5.1; board-ui R1;
//! history-and-event-log R2): the stage-grouped board with the tag filter
//! (inactive tickets excluded), and the ticket History timeline with its
//! database reference at the bottom.
//!
//! Token fixtures are fake placeholders — never real credentials (N2).

use laravel::Application;
use laravel::testing::prelude::*;

use app::domain::{Stage, Ticket as TicketTrait, TicketStatus};
use app::infra::sqlite::tickets::{NewTicket, TicketRepository};

// The ticket-creation gate (enforce-config-dependencies) refuses while
// essential config is unset — these tests create tickets, so they seed it.
#[path = "essential_config/support.rs"]
mod essential_config;

/// A Done ticket, born terminal (ticket-lifecycle R5).
async fn done_ticket() -> String {
    let ticket = TicketRepository
        .create(NewTicket {
            title: "finished work".to_string(),
            description: String::new(),
            stage: Stage::Done,
            tags: vec![],
        })
        .await
        .unwrap();
    TicketRepository
        .set_status(ticket.reference(), TicketStatus::Done)
        .await
        .unwrap();
    ticket.reference().to_string()
}

#[laravel::test]
async fn the_board_groups_tickets_by_stage_in_pipeline_order(app: Application) {
    essential_config::seed().await;
    // ONE ticket advancing in place through the pipeline: Brief (via the
    // API), green-light, then create-spec + create-tasks move it Spec →
    // Tasks on the SAME reference — its card moves columns with it.
    app.post("/api/tickets")
        .json(json!({ "title": "board work", "description": "d", "tags": ["board"] }))
        .await
        .assert_created();
    app.post("/api/tickets/KB-1/green-light").await.assert_ok();
    app.post("/api/tickets/KB-1/create-spec").await.assert_ok();
    app.post("/api/tickets/KB-1/create-tasks").await.assert_ok();

    // A second ticket stays in the Brief column — the board groups BOTH by
    // stage, in pipeline order.
    app.post("/api/tickets")
        .json(json!({ "title": "second work", "description": "d" }))
        .await
        .assert_created();

    app.get("/api/board").await.assert_ok().assert_json(json!({
        "board": [
            { "stage": "brief", "tickets": [{ "reference": "KB-2", "status": "pending" }] },
            { "stage": "spec", "tickets": [] },
            { "stage": "tasks", "tickets": [{ "reference": "KB-1", "status": "pending" }] },
            { "stage": "review", "tickets": [] },
            { "stage": "test", "tickets": [] },
            { "stage": "done", "tickets": [] },
        ]
    }));
}

#[laravel::test]
async fn inactive_tickets_never_appear_on_the_board(app: Application) {
    essential_config::seed().await;
    app.post("/api/tickets")
        .json(json!({ "title": "doomed", "description": "d" }))
        .await
        .assert_created();
    app.post("/api/tickets")
        .json(json!({ "title": "kept", "description": "d" }))
        .await
        .assert_created();

    app.delete("/api/tickets/KB-1").await.assert_ok();

    app.get("/api/board").await.assert_ok().assert_json(json!({
        "board": [
            { "stage": "brief", "tickets": [{ "reference": "KB-2" }] },
        ]
    }));
    // The soft-deleted ticket stays fully queryable elsewhere (ticket-
    // lifecycle R4: soft-deleted data is never removed).
    app.get("/api/tickets/KB-1")
        .await
        .assert_json(json!({ "ticket": { "status": "inactive" } }));
}

#[laravel::test]
async fn the_tag_filter_is_exact_and_agent_generated(app: Application) {
    essential_config::seed().await;
    app.post("/api/tickets")
        .json(json!({ "title": "auth work", "description": "d", "tags": ["auth", "security"] }))
        .await
        .assert_created();
    app.post("/api/tickets")
        .json(json!({ "title": "board work", "description": "d", "tags": ["board"] }))
        .await
        .assert_created();

    // Exact tag match only (board-ui R1: the filter is the agent-generated
    // tag vocabulary).
    app.get("/api/board?tag=auth").await.assert_ok().assert_json(json!({
        "board": [
            { "stage": "brief", "tickets": [{ "reference": "KB-1", "title": "auth work" }] },
        ]
    }));
    // A non-matching (partial) tag matches nothing — not even the prefix.
    app.get("/api/board?tag=secur")
        .await
        .assert_ok()
        .assert_json_count_at("board.0.tickets", 0);
}

#[laravel::test]
async fn history_returns_the_timeline_and_the_database_reference(app: Application) {
    essential_config::seed().await;
    app.post("/api/tickets")
        .json(json!({ "title": "history work", "description": "d" }))
        .await
        .assert_created();
    app.post("/api/tickets/KB-1/green-light").await.assert_ok();

    // The timeline + the database reference the History footer shows
    // (history-and-event-log R2; ticket-lifecycle R6).
    app.get("/api/tickets/KB-1/history")
        .await
        .assert_ok()
        .assert_json(json!({
            "history": {
                "ticket": { "reference": "KB-1" },
                "database_id": 1,
                "events": [
                    { "kind": "ticket_created", "actor": "human-UI" },
                    { "kind": "human_green_light", "actor": "human-UI" },
                ],
            }
        }));
}

#[laravel::test]
async fn done_tickets_stay_fully_queryable(app: Application) {
    let done = done_ticket().await;

    // The Done card shows the database reference for direct lookup
    // (ticket-lifecycle R6) — the board column and the history both work.
    app.get("/api/board").await.assert_json(json!({
        "board": [
            { "stage": "brief", "tickets": [] },
            { "stage": "spec", "tickets": [] },
            { "stage": "tasks", "tickets": [] },
            { "stage": "review", "tickets": [] },
            { "stage": "test", "tickets": [] },
            { "stage": "done", "tickets": [{ "reference": done, "db_id": 1 }] },
        ]
    }));
    app.get(format!("/api/tickets/{done}/history"))
        .await
        .assert_ok()
        .assert_json(json!({ "history": { "database_id": 1 } }));
}

#[laravel::test]
async fn the_read_endpoints_need_the_read_scope(app: Application) {
    use app::infra::sqlite::agent_tokens::AgentTokenRepository;

    AgentTokenRepository
        .create(
            "writer",
            "fake-test-token-board-writer-000000000000000000000",
            vec!["tickets:write".to_string()],
        )
        .await
        .unwrap();

    // A write-scope token cannot read the board or history (403)...
    app.get("/api/board")
        .token("fake-test-token-board-writer-000000000000000000000")
        .await
        .assert_status(403);
    app.get("/api/tickets/KB-1/history")
        .token("fake-test-token-board-writer-000000000000000000000")
        .await
        .assert_status(403);

    // ...but the read scope reads (and the UI path always reads).
    app.get("/api/board").await.assert_ok();
}
