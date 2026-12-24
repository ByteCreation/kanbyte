//! Phase E-1b gate — SSE event stream (task 5.1; design decision 4):
//! endpoint shape (auth contract + the long-lived response) and the stream
//! builder's delivered frames.
//!
//! TESTING NOTE (documented decision): the test client buffers a response
//! body until end-of-stream, and a live SSE stream never ends — the
//! framework (laravel-rust 0.4.0) offers no streaming-response test
//! primitive. So the happy path is covered two ways, as the build plan
//! allows: (a) a timeout-bounded read proves the endpoint opens a
//! long-lived stream (an error response would have completed fast), and
//! (b) a unit-level test drives the stream builder with real logged events
//! and reads the wire frames. `Last-Event-ID` resume is covered by the
//! cursor-parsing unit test + the replay loop in `infra::sse`.
//!
//! Token fixtures are fake placeholders — never real credentials (N2).

use laravel::Application;
use laravel::http::{IntoResponse, sse::EventStream};
use laravel::stream::{StreamExt, iter};
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

use app::application::event_log::EventLogService;
use app::domain::{Actor, EventKind, Stage};
use app::infra::sqlite::agent_tokens::AgentTokenRepository;
use app::infra::sse::{resume_cursor, sse_event};

const STREAM_TOKEN: &str = "fake-test-token-event-reader-000000000000000000000";
const RUNS_TOKEN: &str = "fake-test-token-event-runs-only-000000000000000000";

#[laravel::test]
async fn the_event_stream_requires_a_valid_token(app: Application) {
    app.get("/api/events/stream")
        .token("fake-test-token-never-issued-0000000000000000000000000000")
        .await
        .assert_status(401);
}

#[laravel::test]
async fn the_event_stream_requires_the_tickets_read_scope(app: Application) {
    AgentTokenRepository
        .create("runs-only", RUNS_TOKEN, vec!["runs:write".to_string()])
        .await
        .unwrap();

    // The stream reads the event log — the History timeline's resource
    // (tickets:read), not run writes.
    app.get("/api/events/stream").token(RUNS_TOKEN).await.assert_status(403);
}

#[laravel::test]
async fn the_event_stream_opens_as_a_long_lived_response(app: Application) {
    AgentTokenRepository
        .create("reader", STREAM_TOKEN, vec!["tickets:read".to_string()])
        .await
        .unwrap();

    // Warm the application up (a cheap request), then bound the read: the
    // stream stays open (Elapsed ⇒ the handler returned a live response; an
    // error response would have completed fast — see the module docs).
    app.get("/api/tickets").await.assert_ok();
    let outcome = laravel::task::timeout(2.seconds(), app.get("/api/events/stream").token(STREAM_TOKEN)).await;
    assert!(
        outcome.is_err(),
        "the event stream should stay open (a completed response means an error, not a stream)"
    );
}

#[laravel::test]
async fn the_stream_builder_delivers_logged_events_as_sse_frames(_app: Application) {
    // Real logged events through the hub...
    EventLogService::new()
        .record(
            "KB-1",
            EventKind::TicketCreated,
            Actor::HumanUi,
            "Brief ticket KB-1 created",
        )
        .await
        .unwrap();
    EventLogService::new()
        .record(
            "KB-1",
            EventKind::StageTriggered(Stage::Spec),
            Actor::Auto,
            "Spec stage triggered — ticket advanced in place",
        )
        .await
        .unwrap();
    let events = EventLogService::new().all_events().await.unwrap();
    assert_eq!(events.len(), 2);

    // ...driven through the stream builder: one `update`-named frame per
    // row, id = the global sequence number (the resume anchor), data = the
    // row's JSON. The finite stream ends with the framework's `</stream>`
    // update event; we read the wire response directly. (Frames are owned
    // before the stream is built — `EventStream::new` needs `'static`.)
    let frames: Vec<_> = events.iter().map(sse_event).collect();
    let response = EventStream::new(iter(frames)).into_response();
    assert_eq!(response.headers()["content-type"], "text/event-stream");

    let (_parts, body) = response.into_http().into_parts();
    let mut stream = body.into_data_stream();
    let mut wire = String::new();
    while let Some(chunk) = stream.next().await {
        wire.push_str(&String::from_utf8_lossy(&chunk.unwrap()));
    }

    assert!(wire.contains("event: update"), "frames are update-named:\n{wire}");
    assert!(wire.contains("id: 1"), "frame ids are the event seq:\n{wire}");
    assert!(wire.contains("id: 2"));
    assert!(
        wire.contains("Brief ticket KB-1 created"),
        "the row JSON is the data:\n{wire}"
    );
    assert!(wire.contains("Spec stage triggered — ticket advanced in place"));
    assert!(
        wire.contains("</stream>"),
        "the framework's end event closes the stream:\n{wire}"
    );
}

#[test]
fn the_resume_cursor_parses_last_event_id() {
    // Absent or malformed ⇒ 0 (replay the whole log); a valid seq resumes
    // after it (the browser's Last-Event-ID contract).
    assert_eq!(resume_cursor(None), 0);
    assert_eq!(resume_cursor(Some("")), 0);
    assert_eq!(resume_cursor(Some("not-a-seq")), 0);
    assert_eq!(resume_cursor(Some(" 7 ")), 7);
    assert_eq!(resume_cursor(Some("42")), 42);
}
