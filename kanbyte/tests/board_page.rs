//! Phase F-1 gate — the Board page (task 6.1; board-ui R1/R2/R7 display
//! layer): `GET /` renders the Inertia `Board` page with the stage-grouped
//! board props (the SAME assembly `GET /api/board` renders), the tag-filter
//! vocabulary + `?tag=` filter, and the per-ticket artifact rows the card
//! anatomy reads. The page is a thin client (decision 9): it carries display
//! data only — no UI-only state.

use laravel::Application;
use laravel::testing::prelude::*;

use app::domain::{RunStatus, Stage, Ticket as TicketTrait, TicketStatus, owning_session_name};
use app::infra::sqlite::artifacts::ArtifactRepository;
use app::infra::sqlite::runs::{AgentRunRepository, NewAgentRun};
use app::infra::sqlite::tickets::{NewTicket, TicketRepository};
use app::infra::sqlite::todos::TodoRepository;

// The ticket-creation gate (enforce-config-dependencies) refuses while
// essential config is unset — this test creates tickets, so it seeds it.
#[path = "essential_config/support.rs"]
mod essential_config;

/// A ticket + an artifact + one todo on it (the repository mints the
/// never-reused `todo-{n}` id) — the card's artifact-row fixture.
async fn ticket_with_todo(title: &str, tags: Vec<String>) -> String {
    let ticket = TicketRepository
        .create(NewTicket {
            title: title.to_string(),
            description: format!("{title} description"),
            stage: Stage::Tasks,
            tags,
        })
        .await
        .unwrap();
    let artifact = ArtifactRepository
        .create(ticket.reference(), Stage::Tasks)
        .await
        .unwrap();
    TodoRepository.create(artifact.db_id).await.unwrap();
    ticket.reference().to_string()
}

#[laravel::test]
async fn the_board_page_renders_the_six_stage_columns(app: Application) {
    // An empty board still renders every column (board-ui R1: stable
    // columns — the board handler's empty-column contract).
    app.get("/")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Board")
        .has_count("board", 6)
        .equals("board.0.stage", "brief")
        .equals("board.1.stage", "spec")
        .equals("board.2.stage", "tasks")
        .equals("board.3.stage", "review")
        .equals("board.4.stage", "test")
        .equals("board.5.stage", "done")
        .equals("activeTag", json!(null))
        .has("tags")
        .has("todos")
        .has("dependencies")
        .equals("stalledTickets", json!([]));
}

#[laravel::test]
async fn the_board_page_groups_tickets_and_carries_the_card_data(app: Application) {
    essential_config::seed().await;
    // ONE ticket advancing in place through the pipeline (the API path — the
    // page reads the same services the parity endpoints use): Brief →
    // green-light → Spec → Tasks, all on KB-1.
    app.post("/api/tickets")
        .json(json!({ "title": "board work", "description": "d", "tags": ["alpha", "beta"] }))
        .await
        .assert_created();
    app.post("/api/tickets/KB-1/green-light").await.assert_ok();
    app.post("/api/tickets/KB-1/create-spec").await.assert_ok();
    app.post("/api/tickets/KB-1/create-tasks").await.assert_ok();

    // A second ticket stays in the Brief column — the page groups BOTH.
    app.post("/api/tickets")
        .json(json!({ "title": "second work", "description": "d2" }))
        .await
        .assert_created();

    // The card anatomy reads title/description/tags/reference/db_id off the
    // board resource (board-ui R2; the Done-card database id, R7).
    app.get("/")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Board")
        .equals("board.0.tickets.0.reference", "KB-2")
        .equals("board.2.tickets.0.reference", "KB-1")
        .equals("board.2.tickets.0.title", "board work")
        .equals("board.2.tickets.0.status", "pending")
        .has("board.2.tickets.0.db_id")
        .has("board.2.tickets.0.description")
        .equals("board.2.tickets.0.tags", json!(["alpha", "beta"]))
        .equals("tags", json!(["alpha", "beta"]));
}

#[laravel::test]
async fn the_tag_filter_narrows_the_board_but_keeps_the_full_vocabulary(app: Application) {
    ticket_with_todo("auth work", vec!["auth".to_string()]).await;
    ticket_with_todo("board work", vec!["board".to_string()]).await;

    // The page's `?tag=` filter is the same exact-tag surface as
    // `GET /api/board?tag=` (board-ui R1).
    app.get("/?tag=auth")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Board")
        .has_count("board.2.tickets", 1)
        .equals("board.2.tickets.0.title", "auth work")
        .equals("activeTag", "auth")
        // The filter chips keep the FULL vocabulary: a filter hides cards,
        // but every agent-generated tag stays selectable.
        .equals("tags", json!(["auth", "board"]));
}

#[laravel::test]
async fn the_board_page_carries_the_todo_rows_keyed_by_ticket(app: Application) {
    let reference = ticket_with_todo("todo work", vec![]).await;

    // The artifact rows (board-ui R2; artifacts-and-todos R4) are the
    // `GET /api/todos` resource, grouped by owning ticket reference.
    app.get("/")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Board")
        .satisfies("todos", move |todos: serde_json::Value| {
            todos
                .get(&reference)
                .and_then(|items| items.as_array())
                .is_some_and(|items| {
                    items.len() == 1
                        && items[0]["id"] == json!("todo-1")
                        && items[0]["status"] == json!("future")
                        && items[0]["ticket_reference"] == json!(reference)
                })
        })
        .satisfies("dependencies", |deps: serde_json::Value| deps.is_object());
}

#[laravel::test]
async fn the_done_column_carries_the_database_id_for_the_display(app: Application) {
    // ticket-lifecycle R6 / board-ui R7 display half: the Done card shows
    // its database id (the control-suppression half is F-2).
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
    let db_id = ticket.db_id();

    app.get("/")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Board")
        .equals("board.5.tickets.0.reference", ticket.reference())
        .equals("board.5.tickets.0.status", "done")
        .satisfies("board.5.tickets.0.db_id", move |id: i64| id == db_id);
}

#[laravel::test]
async fn the_board_page_carries_the_run_summaries_for_the_launch_menu(app: Application) {
    // add-session-recovery D6: the launch menu's per-card run summaries ride
    // the page in ONE fetch (the registry-icon-map pattern) — owning run
    // first, then roster runs, each with the menu's fields. A restart-minted
    // owning run (higher id than a roster run) STILL sorts first (the role,
    // not the id, leads).
    let ticket = TicketRepository
        .create(NewTicket {
            title: "launch work".to_string(),
            description: String::new(),
            stage: Stage::Tasks,
            tags: vec![],
        })
        .await
        .unwrap();
    let roster = AgentRunRepository
        .create(NewAgentRun {
            ticket_reference: ticket.reference.to_string(),
            role: Some(app::domain::SubAgentRole::TaskExecutor),
            session_name: format!("{} Tasks TASK-EXECUTOR", ticket.reference),
            opencode_session_id: Some("ses_roster".to_string()),
        })
        .await
        .unwrap();
    let owning = AgentRunRepository
        .create(NewAgentRun {
            ticket_reference: ticket.reference.to_string(),
            role: None,
            session_name: owning_session_name(ticket.reference()),
            opencode_session_id: None,
        })
        .await
        .unwrap();

    app.get("/")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Board")
        .satisfies("runs", move |runs: serde_json::Value| {
            let Some(entries) = runs.get(ticket.reference()).and_then(|items| items.as_array()) else {
                return false;
            };
            entries.len() == 2
                // Owning first despite the roster run's lower id.
                && entries[0]["db_id"] == json!(owning.db_id)
                && entries[0]["owning"] == json!(true)
                && entries[0]["has_session"] == json!(false)
                && entries[0]["has_tab"] == json!(false)
                && entries[1]["db_id"] == json!(roster.db_id)
                && entries[1]["owning"] == json!(false)
                && entries[1]["has_session"] == json!(true)
                && entries[1]["role"] == json!("TASK-EXECUTOR")
        })
        // The launch menu's settings (D6/D7): the read-only endpoint display
        // + the global default model (null when unset).
        .has("opencodeApiUrl")
        .has("opencodeModel");
}

#[laravel::test]
async fn the_board_page_flags_tickets_with_stalled_runs_for_the_badge(app: Application) {
    // F9 stall badge (agent-integration R6; derived display state — no new
    // endpoint): the page carries the ticket references whose agent run the
    // sweep has marked stalled. An ACTIVE run's ticket stays unflagged.
    let stalled_ticket = TicketRepository
        .create(NewTicket {
            title: "stalled work".to_string(),
            description: String::new(),
            stage: Stage::Tasks,
            tags: vec![],
        })
        .await
        .unwrap();
    let active_ticket = TicketRepository
        .create(NewTicket {
            title: "healthy work".to_string(),
            description: String::new(),
            stage: Stage::Tasks,
            tags: vec![],
        })
        .await
        .unwrap();

    let stalled_run = AgentRunRepository
        .create(NewAgentRun {
            ticket_reference: stalled_ticket.reference.to_string(),
            role: None,
            session_name: owning_session_name(&stalled_ticket.reference),
            opencode_session_id: None,
        })
        .await
        .unwrap();
    AgentRunRepository
        .create(NewAgentRun {
            ticket_reference: active_ticket.reference.to_string(),
            role: None,
            session_name: owning_session_name(&active_ticket.reference),
            opencode_session_id: None,
        })
        .await
        .unwrap();
    // The sweep's marking (Active → Stalled) — the badge reads exactly this.
    AgentRunRepository
        .set_status(stalled_run.db_id, RunStatus::Stalled)
        .await
        .unwrap();

    app.get("/")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Board")
        .equals("stalledTickets", json!([stalled_ticket.reference]));
}
