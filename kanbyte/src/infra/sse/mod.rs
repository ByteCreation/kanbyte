//! Server-sent-events adapter (Phase E-1b; design decision 4): pushes the
//! event log to the UI as an event stream.
//!
//! Decision 4: SSE over the same API — single-user, single-container app;
//! polling rejected; broadcasting/WebSockets can replace this later behind
//! the same interface. F7 (Phase F) wires the stream through nginx with
//! buffering off; the framework's [`EventStream`] already sets
//! `x-accel-buffering: no` and a 15s keep-alive comment.
//!
//! **Stream shape** — every event-log row is sent as an SSE frame named
//! `update` (the framework's live-update convention — the `@laravel/stream`
//! hooks, e.g. `useEventStream`, listen for `update`), carrying the row's
//! JSON ([`event_json`] — the canonical wire shape, shared with the History
//! timeline via the handler serializers) with the global sequence number as
//! the frame **id**. The stream ends with the framework's `</stream>` update
//! event when the server shuts down (browsers then reconnect to the new
//! server); on client disconnect the framework drops the producer without
//! reporting an error.
//!
//! **Resume** — a reconnecting browser sends `Last-Event-ID` (the id of the
//! last frame it received). The stream replays every event with a higher seq
//! before switching to live tailing, so no event is missed across a
//! disconnect ([`resume_cursor`]). Absent or malformed header ⇒ full replay.
//!
//! **Liveness** — the event log is SQLite (no pub/sub), so the tail polls the
//! [`EventRepository`] once per second for events after the cursor.
//! Single-user app: one indexed query per second per connected client. The
//! poll is the tail mechanism only — delivery to the UI is push (SSE), not
//! client polling (decision 4's rejection stands).
//!
//! Layering (decision 13): the adapter reads through the Phase C repository
//! (infra → infra) and owns the event-row wire shape so the stream and the
//! History timeline can never drift apart; the handler serializers re-export
//! [`event_json`] for the timeline.

use laravel::http::Json;
use laravel::http::sse::{Event, EventStream};
use laravel::time::ToSpan;
use serde_json::{Value, json};

use crate::infra::sqlite::events::{EventRepository, StoredEvent};

/// The canonical JSON wire shape of one event-log row: the global sequence
/// number, the stored kind/stage strings (they ARE the canonical stored forms
/// — `infra::sqlite::mapping` — so no re-parsing), the actor channel, the
/// detail, and the UTC timestamp. Shared by the SSE stream frames and the
/// History timeline (re-exported from the handler serializers).
pub fn event_json(event: &StoredEvent) -> Value {
    json!({
        "seq": event.seq,
        "kind": event.kind,
        "stage": event.stage,
        "actor": event.actor,
        "detail": event.detail,
        "occurred_at": event.occurred_at.to_string(),
    })
}

/// Maps one event-log row to its SSE frame: `update`-named, id = the global
/// sequence number (the resume anchor), data = the row's JSON.
pub fn sse_event(event: &StoredEvent) -> Event {
    Event::new("update", Json(event_json(event))).id(event.seq.to_string())
}

/// Parses the browser's `Last-Event-ID` resume header into the highest seq
/// the client has seen. Absent or malformed ⇒ `0` (replay the whole log).
pub fn resume_cursor(header: Option<&str>) -> i64 {
    header.and_then(|value| value.trim().parse::<i64>().ok()).unwrap_or(0)
}

/// The event-stream response for a client resuming after `last_event_id`
/// (see [`resume_cursor`]): replays every logged event after the cursor, then
/// tails the log — polling once per second — until the client disconnects or
/// the server shuts down.
pub fn event_stream(last_event_id: i64) -> EventStream {
    EventStream::channel(async move |sender| {
        let events = EventRepository;
        let mut cursor = last_event_id;
        loop {
            for event in events.all_events().await? {
                if event.seq > cursor {
                    sender.send(sse_event(&event)).await?;
                    cursor = event.seq;
                }
            }
            laravel::task::sleep(1.seconds()).await;
        }
    })
}
