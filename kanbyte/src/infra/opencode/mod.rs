//! OpenCode session adapter (Phase D-part-3a): implements the domain
//! [`SessionDriver`](crate::domain::SessionDriver) port over the OpenCode HTTP
//! API with reqwest. The real adapter is for production use; tests use fake
//! drivers (the B8 swap pattern).
//!
//! Wire surface verified against `opencode serve` v2.6.6 (D-part-3a spike,
//! isolated scratch instance):
//!
//! - **Auth**: HTTP Basic, username `opencode`, password = the server's printed
//!   "server password" (`www-authenticate: Basic realm="Secure Area"`). The
//!   config section carries no credential field (src/config is out of this
//!   part's boundary), so the password is read from the `OPENCODE_PASSWORD`
//!   env var (fallback `OPENCODE_SERVER_PASSWORD`) — env-only per reviewer N2,
//!   never committed. Missing password: requests fail closed with a clear 401
//!   error instead of guessing.
//! - **Base path**: the JSON API lives under `/api` (root paths serve the web
//!   UI).
//! - **Create session**: `POST /api/session` `{title}` → 200 `data.id`
//!   (opaque `ses_…` string).
//! - **Rename**: `PATCH /api/session/{id}` `{title}` → **204, empty body**.
//! - **Prompt**: `POST /api/session/{id}/prompt` `{text}` → 200 (message
//!   submission is async; succeeds without a configured LLM provider).
//! - **Sub-agent spawn**: NO dedicated endpoint — a child session via
//!   `POST /api/session` `{parentID, title}` (verified: the child echoes
//!   `parentID`). The domain [`ThinkingLevel`](crate::domain::ThinkingLevel)
//!   is not a first-class spawn parameter in OpenCode (per-model reasoning
//!   config only), so the adapter records it in the child session's `metadata`
//!   — a real `POST /api/session` field — while KanByte's AgentRun stays the
//!   authoritative record of the level run.
//! - **Archive**: `PATCH /api/session/{id}` `{archived: true}` → 204, a SOFT
//!   archive (`time.archived` stamped, session stays queryable). `DELETE` is a
//!   hard delete and is NOT used: KanByte archives, never destroys.
//! - **Availability** (add-session-recovery D1): `GET /api/session/{id}` →
//!   200 `{"data": {...}}` carrying the session record — a live session's
//!   `time` carries NO `archived` key, an archived one stamps
//!   `time.archived`; a missing session answers 404 (`SessionNotFoundError`).
//!   The domain check maps this fail-soft: 200 without an archive stamp →
//!   available; archived / 404 / transport failure → unavailable.

use std::time::Duration;

use serde_json::{Value, json};

use crate::config::services::OpenCode;
use crate::domain::{SessionDriver, SessionDriverError, SessionId, ThinkingLevel};

/// Basic-auth username the OpenCode server expects (spike-verified).
const BASIC_AUTH_USER: &str = "opencode";

/// Env vars carrying the server password, in precedence order (spike-verified
/// names; env-only per reviewer N2).
const PASSWORD_ENV_VARS: [&str; 2] = ["OPENCODE_PASSWORD", "OPENCODE_SERVER_PASSWORD"];

/// The reqwest-backed [`SessionDriver`]: drives an OpenCode server's sessions.
#[derive(Clone)]
pub struct OpenCodeAdapter {
    client: reqwest::Client,
    api_url: String,
    password: Option<String>,
    model: Option<String>,
}

impl std::fmt::Debug for OpenCodeAdapter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Never log the credential (reviewer N2).
        f.debug_struct("OpenCodeAdapter")
            .field("api_url", &self.api_url)
            .field("password", &self.password.as_ref().map(|_| "[redacted]"))
            .field("model", &self.model)
            .finish()
    }
}

impl OpenCodeAdapter {
    /// Explicit construction (tests, custom wiring).
    pub fn new(api_url: impl Into<String>, timeout: Duration, password: Option<String>, model: Option<String>) -> Self {
        let client = reqwest::Client::builder()
            .timeout(timeout)
            .build()
            .expect("OpenCode HTTP client configuration is invalid");
        Self {
            client,
            api_url: api_url.into(),
            password,
            model,
        }
    }

    /// Production construction: api_url + timeout + model from the `OpenCode`
    /// config section (OPENCODE_API_URL / OPENCODE_TIMEOUT_SECONDS /
    /// OPENCODE_MODEL), password from the env vars above.
    pub fn from_config() -> Self {
        let config = laravel::config();
        let section = config.section::<OpenCode>();
        Self::new(
            section.api_url.clone(),
            *section.timeout,
            password_from_env(),
            section.model.clone(),
        )
    }

    /// Resolved construction (add-settings-page task 3.3): the caller supplies
    /// the endpoint + model it resolved through the settings service (db
    /// override → env → default, read per use); the timeout stays config-tier
    /// (not a settings item) and the password stays env-only (D5 — never
    /// configurable, never resolved here).
    pub fn from_resolved(api_url: String, model: Option<String>) -> Self {
        let config = laravel::config();
        Self::new(
            api_url,
            *config.section::<OpenCode>().timeout,
            password_from_env(),
            model,
        )
    }

    /// The `model` override for session creation (add-live-agent-spawn): the
    /// configured `providerID/modelID` in OpenCode's payload shape. Unset →
    /// no override (the server's default applies); set but unparseable →
    /// warned, no override.
    fn model_override(&self) -> Option<Value> {
        parse_model_override(self.model.as_deref())
    }

    /// Sends one API request, mapping the spike-verified response shapes onto
    /// the domain error. 2xx without a body (204 renames/archives) succeeds;
    /// 4xx rejects (with a credential hint on 401); 5xx and transport failures
    /// are unreachable.
    async fn request(
        &self,
        method: reqwest::Method,
        path: &str,
        body: Option<Value>,
    ) -> Result<Value, SessionDriverError> {
        let url = format!("{}{}", self.api_url.trim_end_matches('/'), path_with_api_prefix(path));
        let mut request = self.client.request(method, &url);
        if let Some(password) = &self.password {
            request = request.basic_auth(BASIC_AUTH_USER, Some(password));
        }
        if let Some(body) = body {
            request = request.json(&body);
        }

        let response = request
            .send()
            .await
            .map_err(|error| SessionDriverError::Unreachable(format!("{} — {error}", self.api_url)))?;
        let status = response.status();
        let text = response.text().await.unwrap_or_default();

        if status.is_success() {
            return if text.trim().is_empty() {
                Ok(Value::Null)
            } else {
                serde_json::from_str(&text)
                    .map_err(|error| SessionDriverError::Rejected(format!("malformed response: {error}")))
            };
        }
        let message = serde_json::from_str::<Value>(&text)
            .ok()
            .and_then(|body| body.get("message").and_then(Value::as_str).map(str::to_string))
            .unwrap_or_else(|| format!("HTTP {}", status.as_u16()));
        if status == reqwest::StatusCode::UNAUTHORIZED {
            return Err(SessionDriverError::Rejected(format!(
                "{message} — set OPENCODE_PASSWORD to the OpenCode server password"
            )));
        }
        if status.is_client_error() {
            return Err(SessionDriverError::Rejected(message));
        }
        Err(SessionDriverError::Unreachable(message))
    }

    /// The opaque session id from a `data.id` response (create/spawn).
    fn session_id_from(response: &Value, action: &str) -> Result<SessionId, SessionDriverError> {
        response
            .get("data")
            .and_then(|data| data.get("id"))
            .and_then(Value::as_str)
            .map(SessionId::new)
            .ok_or_else(|| SessionDriverError::Rejected(format!("{action} returned no session id in data.id")))
    }
}

/// The availability read (add-session-recovery D1): available = the session
/// record EXISTS and its `time.archived` stamp is absent/null — the soft-
/// archive state KanByte's own closures produce (spike-verified wire shape:
/// `{"data": {..., "time": {...}}}`). A response without a `data` record is
/// not confirmable available, so it reads unavailable (fail-soft).
fn session_not_archived(response: &Value) -> bool {
    let Some(data) = response.get("data") else {
        return false;
    };
    data.get("time")
        .and_then(|time| time.get("archived"))
        .is_none_or(|archived| archived.is_null())
}

fn path_with_api_prefix(path: &str) -> String {
    format!("/api/{}", path.trim_start_matches('/'))
}

fn password_from_env() -> Option<String> {
    PASSWORD_ENV_VARS
        .iter()
        .find_map(|name| std::env::var(name).ok().filter(|value| !value.is_empty()))
}

fn thinking_tag(level: ThinkingLevel) -> &'static str {
    match level {
        ThinkingLevel::Default => "default",
        ThinkingLevel::High => "high",
    }
}

impl SessionDriver for OpenCodeAdapter {
    async fn create_session(&mut self, title: &str) -> Result<SessionId, SessionDriverError> {
        let mut body = json!({ "title": title });
        if let Some(model) = self.model_override() {
            body["model"] = model;
        }
        let response = self.request(reqwest::Method::POST, "/session", Some(body)).await?;
        Self::session_id_from(&response, "create_session")
    }

    async fn rename_session(&mut self, session: &SessionId, title: &str) -> Result<(), SessionDriverError> {
        self.request(
            reqwest::Method::PATCH,
            &format!("/session/{}", session.as_str()),
            Some(json!({ "title": title })),
        )
        .await?;
        Ok(())
    }

    async fn send_prompt(&mut self, session: &SessionId, prompt: &str) -> Result<(), SessionDriverError> {
        self.request(
            reqwest::Method::POST,
            &format!("/session/{}/prompt", session.as_str()),
            Some(json!({ "text": prompt })),
        )
        .await?;
        Ok(())
    }

    async fn archive_session(&mut self, session: &SessionId) -> Result<(), SessionDriverError> {
        // Soft archive (spike-verified): the session stays queryable; DELETE
        // would hard-delete and KanByte never destroys sessions.
        self.request(
            reqwest::Method::PATCH,
            &format!("/session/{}", session.as_str()),
            Some(json!({ "archived": true })),
        )
        .await?;
        Ok(())
    }

    async fn session_available(&mut self, session: &SessionId) -> bool {
        // Fail-soft by contract (add-session-recovery D1): every failure mode
        // — 404, 5xx, transport, malformed body — reads as UNAVAILABLE, never
        // as an error that blocks recovery; the restart path is the fallback.
        match self
            .request(reqwest::Method::GET, &format!("/session/{}", session.as_str()), None)
            .await
        {
            Ok(response) => session_not_archived(&response),
            Err(error) => {
                tracing::warn!(
                    session = session.as_str(),
                    %error,
                    "session availability check failed — reading the session as unavailable"
                );
                false
            }
        }
    }

    async fn spawn_sub_agent(
        &mut self,
        parent: &SessionId,
        title: &str,
        thinking: ThinkingLevel,
    ) -> Result<SessionId, SessionDriverError> {
        // No dedicated spawn endpoint exists (spike): a sub-agent is a child
        // session. The thinking level rides in the session metadata because
        // OpenCode has no first-class spawn-time thinking parameter; the
        // AgentRun record stays authoritative. The model override pins roster
        // sessions to the same model as the owning session (add-live-agent-
        // spawn): children do not inherit the parent's model.
        let mut body = json!({
            "parentID": parent.as_str(),
            "title": title,
            "metadata": { "kanbyte.thinking": thinking_tag(thinking) },
        });
        if let Some(model) = self.model_override() {
            body["model"] = model;
        }
        let response = self.request(reqwest::Method::POST, "/session", Some(body)).await?;
        Self::session_id_from(&response, "spawn_sub_agent")
    }
}

/// The `model` override parse (add-live-agent-spawn): `providerID/modelID` →
/// OpenCode's `{"providerID": ..., "id": ...}` payload shape. Unset or
/// malformed (no slash, empty side) → `None` (the server's default applies),
/// malformed warned. Pure so the unit tests never build an HTTP client (the
/// lib-test env has no rustls crypto provider; the app installs one at boot).
fn parse_model_override(model: Option<&str>) -> Option<Value> {
    let model = model?;
    let (provider_id, id) = model.split_once('/').unwrap_or(("", ""));
    if provider_id.is_empty() || id.is_empty() {
        tracing::warn!(
            model,
            "OPENCODE_MODEL is not providerID/modelID — spawned sessions fall back to the server default"
        );
        return None;
    }
    Some(json!({ "providerID": provider_id, "id": id }))
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::sync::mpsc;

    use super::*;

    #[test]
    fn the_model_override_parses_provider_and_id() {
        assert_eq!(
            parse_model_override(Some("llama-local/qwen4-35b-a3b-strata")),
            Some(json!({ "providerID": "llama-local", "id": "qwen4-35b-a3b-strata" }))
        );
    }

    #[test]
    fn the_model_override_keeps_slash_bearing_ids_intact() {
        assert_eq!(
            parse_model_override(Some("openai/gpt-4:variant")),
            Some(json!({ "providerID": "openai", "id": "gpt-4:variant" }))
        );
    }

    #[test]
    fn an_unset_or_malformed_model_yields_no_override() {
        assert_eq!(parse_model_override(None), None);
        assert_eq!(parse_model_override(Some("no-slash")), None);
        assert_eq!(parse_model_override(Some("/leading")), None);
        assert_eq!(parse_model_override(Some("trailing/")), None);
    }

    #[test]
    fn the_api_prefix_helper_handles_both_path_shapes() {
        assert_eq!(path_with_api_prefix("/session"), "/api/session");
        assert_eq!(path_with_api_prefix("session"), "/api/session");
        assert_eq!(
            path_with_api_prefix("/session/ses_1/prompt"),
            "/api/session/ses_1/prompt"
        );
    }

    #[test]
    fn thinking_tags_match_the_spike_metadata_shape() {
        assert_eq!(thinking_tag(ThinkingLevel::Default), "default");
        assert_eq!(thinking_tag(ThinkingLevel::High), "high");
    }

    #[test]
    fn the_availability_read_maps_the_documented_session_shape() {
        // Pure (no client): the wire-shape mapping behind session_available.
        assert!(session_not_archived(
            &json!({ "data": { "id": "ses_1", "time": { "created": 1 } } })
        ));
        assert!(session_not_archived(
            &json!({ "data": { "time": { "archived": null } } })
        ));
        assert!(
            !session_not_archived(&json!({ "data": { "time": { "archived": 1_700_000_000_000_u64 } } })),
            "an archived session is unavailable"
        );
        assert!(
            !session_not_archived(&json!({ "_tag": "SessionNotFoundError" })),
            "no record → unavailable"
        );
    }

    /// Installs the process crypto provider once (idempotent upstream; the
    /// Once keeps parallel shim tests from racing the first client build).
    /// reqwest's TLS stack arrives via laravel-rust-http's feature
    /// unification WITHOUT a provider, and `Client::builder().build()` panics
    /// without one — even for plain HTTP.
    fn ensure_crypto_provider() {
        static PROVIDER: std::sync::Once = std::sync::Once::new();
        PROVIDER.call_once(laravel_core::tls::install_crypto_provider);
    }

    /// Boots a one-shot HTTP shim: accepts the first connection, drains the
    /// request head (sent back through the channel), and answers with
    /// `response` (a complete raw HTTP/1.1 message with `Connection: close`).
    /// Returns the shim's base URL + the request-head receiver.
    fn shim_server(response: String) -> (String, mpsc::Receiver<String>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("the shim binds an ephemeral port");
        let addr = listener.local_addr().expect("the shim's local address");
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let Ok((mut stream, _peer)) = listener.accept() else {
                return;
            };
            let mut head = Vec::new();
            let mut chunk = [0u8; 256];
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
            let _ = sender.send(String::from_utf8_lossy(&head).into_owned());
            let _ = stream.write_all(response.as_bytes());
            let _ = stream.flush();
        });
        (format!("http://{addr}"), receiver)
    }

    /// A complete raw HTTP/1.1 response message for the shim.
    fn http_response(status: &str, body: &str) -> String {
        format!(
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
    }

    #[tokio::test]
    async fn a_live_session_reads_available() {
        ensure_crypto_provider();
        let (url, _requests) = shim_server(http_response(
            "200 OK",
            r#"{"data":{"id":"ses_1","time":{"created":1700000000000}}}"#,
        ));
        let mut adapter = OpenCodeAdapter::new(url, Duration::from_secs(2), None, None);

        assert!(adapter.session_available(&SessionId::new("ses_1")).await);
    }

    #[tokio::test]
    async fn an_archived_session_reads_unavailable() {
        ensure_crypto_provider();
        let (url, _requests) = shim_server(http_response(
            "200 OK",
            r#"{"data":{"id":"ses_1","time":{"created":1700000000000,"archived":1700000009000}}}"#,
        ));
        let mut adapter = OpenCodeAdapter::new(url, Duration::from_secs(2), None, None);

        assert!(!adapter.session_available(&SessionId::new("ses_1")).await);
    }

    #[tokio::test]
    async fn a_missing_session_reads_unavailable() {
        ensure_crypto_provider();
        let (url, _requests) = shim_server(http_response(
            "404 Not Found",
            r#"{"_tag":"SessionNotFoundError","message":"Session not found"}"#,
        ));
        let mut adapter = OpenCodeAdapter::new(url, Duration::from_secs(2), None, None);

        assert!(!adapter.session_available(&SessionId::new("ses_missing")).await);
    }

    #[tokio::test]
    async fn an_unreachable_endpoint_reads_unavailable_fail_soft() {
        ensure_crypto_provider();
        // Port 1: nothing listens, the connection is refused — the transport-
        // failure rung of the fail-soft ladder (never an error).
        let mut adapter = OpenCodeAdapter::new("http://127.0.0.1:1", Duration::from_secs(2), None, None);

        assert!(!adapter.session_available(&SessionId::new("ses_1")).await);
    }

    #[tokio::test]
    async fn the_availability_check_targets_the_documented_get_path() {
        ensure_crypto_provider();
        let (url, requests) = shim_server(http_response("200 OK", r#"{"data":{"time":{}}}"#));
        let mut adapter = OpenCodeAdapter::new(url, Duration::from_secs(2), None, None);

        adapter.session_available(&SessionId::new("ses_42")).await;
        let request = requests.recv().expect("the shim received the request");
        assert!(
            request.starts_with("GET /api/session/ses_42 "),
            "the availability check's request line drifted: {request}"
        );
    }
}
