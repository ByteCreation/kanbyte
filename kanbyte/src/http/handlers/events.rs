//! Event-stream handler (Phase E-1b; task 5.1; design decision 4): the SSE
//! endpoint that pushes the event log to the UI as live frames. F7 (Phase F)
//! wires it through nginx with buffering off; the adapter
//! ([`crate::infra::sse`]) sets `x-accel-buffering: no` itself.

use laravel::http::{Request, sse::EventStream};

/// `GET /api/events/stream` — the live event stream: replays every logged
/// event (or, with a `Last-Event-ID` resume header, every event after the
/// client's last frame), then tails the log — one `update`-named SSE frame
/// per event-log row, id = the global sequence number. Long-lived connection:
/// the response streams until the client disconnects or the server shuts down.
pub async fn stream(request: Request) -> EventStream {
    let last_event_id = crate::infra::sse::resume_cursor(
        request
            .headers()
            .get("last-event-id")
            .and_then(|value| value.to_str().ok()),
    );
    crate::infra::sse::event_stream(last_event_id)
}
