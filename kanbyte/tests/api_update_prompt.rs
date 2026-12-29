//! Phase E-2 follow-up gate — the update-prompt endpoint (board-ui R3/F3;
//! adjudicated E2-FLAG-1): the Update control's DEDICATED parity endpoint —
//! a prompt to the agent executing the ticket, distinct from the review-
//! prompt channel (R4: review/edit request). The event carries the
//! update-specific detail; the guard family mirrors review-prompt (Done 409
//! / inactive 422 / empty message 422) plus the auth contract (401/403).
//!
//! The dual-path parity check for this endpoint lives with the contract
//! pilots (`tests/contract.rs::the_update_prompt_pilot_...`) — the harness's
//! rules applied to the new endpoint.
//!
//! Token fixtures are fake placeholders — never real credentials (N2).

use laravel::Application;
use laravel::testing::prelude::*;

use app::application::event_log::EventLogService;
use app::domain::{Stage, Ticket as TicketTrait, TicketStatus};
use app::infra::sqlite::agent_tokens::AgentTokenRepository;
use app::infra::sqlite::tickets::{NewTicket, TicketRepository};

// The ticket-creation gate (enforce-config-dependencies) refuses while
// essential config is unset — these tests create tickets, so they seed it.
#[path = "essential_config/support.rs"]
mod essential_config;

/// Fake, non-secret placeholder token values (reviewer N2).
const AGENT_TOKEN: &str = "fake-test-token-update-prompt-agent-00000000000000000";
const READ_ONLY_TOKEN: &str = "fake-test-token-update-prompt-reader-000000000000000";

/// A ticket through the API; returns its reference.
async fn ticket(app: &Application) -> String {
    essential_config::seed().await;
    app.post("/api/tickets")
        .json(json!({ "title": "update prompt work", "description": "d" }))
        .await
        .assert_created();
    "KB-1".to_string()
}

/// A Done ticket, born terminal (ticket-lifecycle R5).
async fn done_ticket() -> String {
    let ticket = TicketRepository
        .create(NewTicket {
            title: "finished".to_string(),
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
async fn the_update_prompt_channel_logs_the_message_on_the_owning_ticket(app: Application) {
    ticket(&app).await;

    // The UI path (no bearer token ⇒ HumanUi, gap G5).
    app.post("/api/tickets/KB-1/update-prompt")
        .json(json!({ "message": "wrap the migration in a transaction" }))
        .await
        .assert_ok()
        .assert_json(json!({ "ticket": { "reference": "KB-1", "stage": "brief" } }));

    let events = EventLogService::new().events_for("KB-1").await.unwrap();
    assert_eq!(events.len(), 2); // ticket_created + the prompt event
    assert_eq!(events[1].kind, "message_injected");
    assert_eq!(events[1].actor, "human-UI");
    // The UPDATE-specific detail — the reason the endpoint is dedicated
    // instead of reusing the review-prompt channel (E2-FLAG-1 adjudication).
    assert_eq!(
        events[1].detail,
        "update prompt to the executing agent: wrap the migration in a transaction"
    );
}

#[laravel::test]
async fn an_agent_token_records_its_channel_on_the_update_prompt(app: Application) {
    AgentTokenRepository
        .create(
            "kb-agent",
            AGENT_TOKEN,
            vec!["tickets:write".to_string(), "actor:kanbyte-agent".to_string()],
        )
        .await
        .unwrap();
    ticket(&app).await;

    app.post("/api/tickets/KB-1/update-prompt")
        .token(AGENT_TOKEN)
        .json(json!({ "message": "please prioritize the reversible migration" }))
        .await
        .assert_ok();

    let events = EventLogService::new().events_for("KB-1").await.unwrap();
    assert_eq!(events[1].kind, "message_injected");
    assert_eq!(events[1].actor, "KanByte agent");
    assert_eq!(
        events[1].detail,
        "update prompt to the executing agent: please prioritize the reversible migration"
    );
}

#[laravel::test]
async fn the_update_prompt_respects_the_ticket_guards(app: Application) {
    ticket(&app).await;

    // An empty message is refused (the prompt must carry text)...
    app.post("/api/tickets/KB-1/update-prompt")
        .json(json!({ "message": "" }))
        .await
        .assert_status(422);

    // ...and so is a missing one.
    app.post("/api/tickets/KB-1/update-prompt")
        .json(json!({}))
        .await
        .assert_status(422);

    // Inactive refuses (restore first) — the review-prompt guard family.
    app.delete("/api/tickets/KB-1").await.assert_ok();
    app.post("/api/tickets/KB-1/update-prompt")
        .json(json!({ "message": "x" }))
        .await
        .assert_status(422);

    // Done is terminal.
    let done = done_ticket().await;
    app.post(format!("/api/tickets/{done}/update-prompt"))
        .json(json!({ "message": "x" }))
        .await
        .assert_status(409);
}

#[laravel::test]
async fn the_update_prompt_follows_the_auth_contract(app: Application) {
    AgentTokenRepository
        .create("reader", READ_ONLY_TOKEN, vec!["tickets:read".to_string()])
        .await
        .unwrap();
    ticket(&app).await;

    // Invalid token ⇒ 401.
    app.post("/api/tickets/KB-1/update-prompt")
        .token("fake-test-token-that-was-never-issued-00000000000000000")
        .json(json!({ "message": "x" }))
        .await
        .assert_status(401);

    // Insufficient scope ⇒ 403 (a read-only token cannot prompt).
    app.post("/api/tickets/KB-1/update-prompt")
        .token(READ_ONLY_TOKEN)
        .json(json!({ "message": "x" }))
        .await
        .assert_status(403);

    // The write scope gets through.
    AgentTokenRepository
        .create(
            "writer",
            AGENT_TOKEN,
            vec!["tickets:write".to_string(), "actor:kanbyte-agent".to_string()],
        )
        .await
        .unwrap();
    app.post("/api/tickets/KB-1/update-prompt")
        .token(AGENT_TOKEN)
        .json(json!({ "message": "x" }))
        .await
        .assert_ok();
}
