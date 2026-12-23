//! Shared scaffolding for the session-recovery test legs (add-session-recovery
//! task 2.2 + 6.1): a rule-based OpenCode HTTP shim and the hermetic app
//! fixture both `tests/api_session_recovery.rs` and the contract pilots in
//! `tests/contract.rs` include (via `#[path]`).
//!
//! Hermeticity rules (the change's isolation contract):
//!
//! - The OpenCode endpoint is NEVER the developer's `.env` server: the fixture
//!   points `opencode_api_url` at the shim (an ephemeral-port listener) through
//!   the scratch kanbyte.env (the settings env tier retired —
//!   add-file-driven-config D4 — so the endpoint rides the FILE tier).
//! - `herdr_bin` points at a DEAD path (file tier too): the real adapter
//!   degrades to synthetic handles (warned) and the tab records still attach to
//!   runs — the DB record is what the tests assert. No real herdr workspace or
//!   tab is ever touched (the real herdr EXISTS on the node — the dead path is
//!   the only guard).
//! - The model pin stays UNSET (no `opencode_model` entry ⇒ the server's own
//!   default); the password is env-only (D5) and never read here.

use std::io::{Read, Write};
use std::net::TcpListener;

use laravel::Application;

/// A dead herdr binary path: every herdr call degrades (the adapter's
/// fail-soft ladder), so the legs never touch a real herdr.
pub const DEAD_HERDR_BIN: &str = "/nonexistent/herdr-kanbyte-session-recovery-test";

/// Boots the OpenCode shim: an ephemeral-port listener answering the
/// documented wire shapes, rule-based on the session id (no shared state, so
/// parallel tests never race):
///
/// - `GET /api/session/{id}` — id ending `_gone` → 404 (missing); id ending
///   `_archived` → 200 carrying a `time.archived` stamp; otherwise → 200
///   live (available).
/// - `POST /api/session` → 200 `{"data": {"id": "ses_new"}}` — the SAME id
///   every time (deterministic across chains, so parity frames match).
/// - `POST /api/session/{id}/prompt` → 200 (the prompt is accepted).
/// - anything else → 404.
pub struct OpenCodeShim {
    /// The shim's base URL (no trailing slash) — the `opencode_api_url` file entry.
    pub base_url: String,
}

impl OpenCodeShim {
    /// Starts the shim on an ephemeral port. The listener thread serves until
    /// the test process exits (orphan threads never block it).
    pub fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("the shim binds an ephemeral port");
        let addr = listener.local_addr().expect("the shim's local address");
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let mut head = Vec::new();
                let mut chunk = [0u8; 512];
                loop {
                    match stream.read(&mut chunk) {
                        Ok(0) => break,
                        Ok(read) => {
                            head.extend_from_slice(&chunk[..read]);
                            if head.windows(4).any(|window| window == b"\r\n\r\n") || head.len() > 65_536 {
                                break;
                            }
                        }
                        Err(_) => break,
                    }
                }
                let (status, body) = route(String::from_utf8_lossy(&head).into_owned());
                let response = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(response.as_bytes());
                let _ = stream.flush();
            }
        });
        Self {
            base_url: format!("http://{addr}"),
        }
    }
}

/// The request head's first line → `(status, body)` per the shim's rules.
fn route(head: String) -> (String, String) {
    let request_line = head.lines().next().unwrap_or_default();
    let mut parts = request_line.split(' ');
    let method = parts.next().unwrap_or_default();
    let path = parts.next().unwrap_or_default();

    if let Some(id) = path.strip_prefix("/api/session/") {
        if id.is_empty() {
            return ("404 Not Found".into(), r#"{"_tag":"NotFound"}"#.into());
        }
        // `POST /api/session/{id}/prompt` — the regeneration prompt lands.
        if method == "POST" && path.ends_with("/prompt") {
            return ("200 OK".into(), r#"{"ok":true}"#.into());
        }
        if method == "GET" {
            if id.ends_with("_gone") {
                return (
                    "404 Not Found".into(),
                    r#"{"_tag":"SessionNotFoundError","message":"Session not found"}"#.into(),
                );
            }
            if id.ends_with("_archived") {
                return (
                    "200 OK".into(),
                    format!(
                        r#"{{"data":{{"id":"{id}","time":{{"created":1700000000000,"archived":1700000009000}}}}}}"#
                    ),
                );
            }
            return (
                "200 OK".into(),
                format!(r#"{{"data":{{"id":"{id}","time":{{"created":1700000000000}}}}}}"#),
            );
        }
    }
    if method == "POST" && path == "/api/session" {
        // The create answer: one deterministic id every time (the parity
        // frames must match across the two channels).
        return ("200 OK".into(), r#"{"data":{"id":"ses_new"}}"#.into());
    }
    ("404 Not Found".into(), r#"{"_tag":"NotFound"}"#.into())
}

/// The hermetic recovery app: the OpenCode endpoint at the shim (started here
/// — the URL is baked into the scratch kanbyte.env), a DEAD herdr binary (the
/// adapter degrades to synthetic handles; the DB tab records still attach),
/// and no model pin (unset ⇒ the server's own default). The settings env tier
/// is retired (add-file-driven-config D4), so these ride the FILE tier — the
/// pre-written scratch conf, not `with_env`. `KANBYTE_LIVE_SPAWN` stays off
/// (registry default; the cost gate).
pub fn app_recovery() -> Application {
    let shim = OpenCodeShim::start();
    let conf = format!("opencode_api_url = {}\nherdr_bin = {DEAD_HERDR_BIN}\n", shim.base_url);
    app::testing::configure_with_conf(&conf).create()
}
