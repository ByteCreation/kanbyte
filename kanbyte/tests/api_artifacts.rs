//! Phase E-1b gate — artifact read endpoints (task 5.1; artifacts-and-todos
//! R1): the ticket's current artifact version and the append-only version
//! log. Versions are immutable once written — regeneration appends, never
//! overwrites; the endpoints are read-only over the service.
//!
//! Token fixtures are fake placeholders — never real credentials (N2).

use laravel::Application;
use laravel::testing::prelude::*;

use app::application::artifacts::ArtifactService;
use app::domain::{Actor, Stage};
use app::infra::sqlite::agent_tokens::AgentTokenRepository;
use app::infra::sqlite::artifacts::ArtifactRepository;
use app::infra::sqlite::tickets::{NewTicket, TicketRepository};

/// Fake, non-secret placeholder token values (reviewer N2).
const READ_ONLY_TOKEN: &str = "fake-test-token-artifact-reader-00000000000000000000000";
const TODO_TOKEN: &str = "fake-test-token-artifact-todo-only-00000000000000000000";

/// A ticket row (the artifact hangs off it).
async fn ticket() -> String {
    let ticket = TicketRepository
        .create(NewTicket {
            title: "artifact work".to_string(),
            description: String::new(),
            stage: Stage::Tasks,
            tags: vec![],
        })
        .await
        .unwrap();
    ticket.reference.to_string()
}

#[laravel::test]
async fn the_artifact_endpoint_reads_the_current_version_and_the_append_only_log(app: Application) {
    let reference = ticket().await;
    let artifact = ArtifactRepository.create(&reference, Stage::Tasks).await.unwrap();
    ArtifactRepository
        .append_version(artifact.db_id, "the first draft")
        .await
        .unwrap();
    ArtifactRepository
        .append_version(artifact.db_id, "the regenerated draft")
        .await
        .unwrap();

    // Current = the latest append (versions are immutable; R1).
    app.get("/api/tickets/KB-1/artifact")
        .await
        .assert_ok()
        .assert_json(json!({ "artifact": { "version": 2, "content": "the regenerated draft" } }));

    // The version log: every immutable version, oldest first.
    app.get("/api/tickets/KB-1/artifact/versions")
        .await
        .assert_ok()
        .assert_json(json!({
            "versions": [
                { "version": 1, "content": "the first draft" },
                { "version": 2, "content": "the regenerated draft" },
            ]
        }));
}

#[laravel::test]
async fn a_ticket_without_an_artifact_reports_404_on_the_current_and_an_empty_log(app: Application) {
    ticket().await;

    app.get("/api/tickets/KB-1/artifact").await.assert_status(404);
    app.get("/api/tickets/KB-1/artifact/versions")
        .await
        .assert_ok()
        .assert_json(json!({ "versions": [] }));
}

#[laravel::test]
async fn unknown_tickets_refuse_the_artifact_reads(app: Application) {
    app.get("/api/tickets/KB-9/artifact").await.assert_status(404);
    app.get("/api/tickets/KB-9/artifact/versions").await.assert_status(404);
}

#[laravel::test]
async fn the_artifact_reads_follow_the_auth_contract(app: Application) {
    let reference = ticket().await;
    // The real write path: one append creates the artifact and seeds v1.
    ArtifactService::new()
        .append_version(&reference, Stage::Tasks, "the draft", Actor::HumanUi)
        .await
        .unwrap();

    AgentTokenRepository
        .create("reader", READ_ONLY_TOKEN, vec!["tickets:read".to_string()])
        .await
        .unwrap();
    AgentTokenRepository
        .create("todo-only", TODO_TOKEN, vec!["todos:read".to_string()])
        .await
        .unwrap();

    // Invalid token ⇒ 401.
    app.get("/api/tickets/KB-1/artifact")
        .token("fake-test-token-never-issued-0000000000000000000000000000")
        .await
        .assert_status(401);
    // Insufficient scope ⇒ 403.
    app.get("/api/tickets/KB-1/artifact")
        .token(TODO_TOKEN)
        .await
        .assert_status(403);
    // The declared scope reads.
    app.get("/api/tickets/KB-1/artifact")
        .token(READ_ONLY_TOKEN)
        .await
        .assert_ok();
}
