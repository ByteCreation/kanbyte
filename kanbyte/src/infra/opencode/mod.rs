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
//!   — a real `POST /api/session` field — while Kanbyte's AgentRun stays the
//!   authoritative record of the level run.
//! - **Archive**: `PATCH /api/session/{id}` `{archived: true}` → 204, a SOFT
//!   archive (`time.archived` stamped, session stays queryable). `DELETE` is a
//!   hard delete and is NOT used: Kanbyte archives, never destroys.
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

/// The ONE general degradation warning (surface-model-retrieval-failures
/// Batch 2, design decision 10 — the owner's copy, typo-corrected): EVERY
/// degradation mode (empty-for-entered-dir / empty-unscoped / unreachable)
/// carries this string. The directory-specific explanation + the manual-entry
/// clause DROP (the UI suffixes carry the sign-post exactly once — decision
/// 11); the raw error detail drops from the UI (the `tracing::warn!` in
/// `discover_models` keeps it server-side — decision 9). "OpenCode API URL"
/// matches the registry label (settings.rs) exactly. The wire shape is
/// UNCHANGED: `warning` stays `Option<String>` (None on success).
const MODEL_DEGRADATION_WARNING: &str = "The model list cannot be retrieved at this time. Refresh the list to try again, or check the OpenCode API URL is valid.";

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

    /// Resolved construction (add-settings-page task 3.3; add-file-driven-
    /// config D4): the caller supplies the endpoint + model it resolved
    /// through the settings service (kanbyte.env → default, read per use);
    /// the timeout stays config-tier (OPENCODE_TIMEOUT_SECONDS — NOT a
    /// settings item) and the password stays env-only (D5 — never
    /// configurable, never resolved here). The old `from_config` (the
    /// endpoint/model straight from the config section) retired with the
    /// settings env tier — it had no callers: every construction goes through
    /// `from_resolved`.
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

    /// Model discovery (add-file-driven-config D8): `GET /api/model` (optionally
    /// scoped to a directory via `location[directory]`) + `GET /api/model/
    /// default` — both answer the `{location, data}` envelope, and the proxy
    /// reads `data`, never the top level. The GRACEFUL LADDER, never an error:
    /// an unreachable server or an empty listing yields an empty list + the
    /// default if readable + a warning (the UI offers manual entry). No
    /// caching — a live query per request. The password stays env-only (it
    /// rides `self.password`, read via `password_from_env` at construction).
    pub async fn discover_models(&self, directory: Option<&str>) -> ModelDiscovery {
        // The listing: scoped to the entered directory when one is set (a
        // typo'd/stale dir answers EMPTY — the warning below is the safety
        // net); unset → the server default location.
        let list_path = match directory {
            Some(dir) => format!("model?location%5Bdirectory%5D={}", encode_query_component(dir)),
            None => "model".to_string(),
        };
        let mut models = Vec::new();
        let mut location = None;
        let mut warning = None;

        match self.request(reqwest::Method::GET, &list_path, None).await {
            Ok(response) => {
                location = response.get("location").filter(|value| !value.is_null()).cloned();
                if let Some(list) = response.get("data").and_then(Value::as_array) {
                    models = list.iter().filter_map(map_model_info).collect();
                }
                if models.is_empty() {
                    // The GENERAL copy for every degradation mode (Batch 2
                    // decision 9 — the variant split drops; the directory
                    // context lives in the server log, not the UI).
                    warning = Some(MODEL_DEGRADATION_WARNING.to_string());
                }
            }
            Err(error) => {
                // The raw error detail STAYS here (the log home — Batch 2
                // decision 9); the UI carries only the general copy.
                tracing::warn!(%error, "model discovery could not reach the OpenCode server — degrading to an empty listing");
                warning = Some(MODEL_DEGRADATION_WARNING.to_string());
            }
        }

        // The server default: best-effort (its own failure is not fatal to the
        // listing — "default if readable"). The Model.Info is nested under
        // `data` (the same envelope as the listing).
        let default = match self.request(reqwest::Method::GET, "model/default", None).await {
            Ok(response) => response.get("data").filter(|value| !value.is_null()).cloned(),
            Err(error) => {
                tracing::warn!(%error, "the OpenCode server default model could not be read — discovery ships without it");
                None
            }
        };

        ModelDiscovery {
            models,
            default,
            location,
            warning,
        }
    }
}

/// The availability read (add-session-recovery D1): available = the session
/// record EXISTS and its `time.archived` stamp is absent/null — the soft-
/// archive state Kanbyte's own closures produce (spike-verified wire shape:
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
        // would hard-delete and Kanbyte never destroys sessions.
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

/// One discovered model (add-file-driven-config D8): the Model.Info fields the
/// wizard + the Settings picker present, serialized in the wire shape
/// (`providerID`/`modelID`/`name`). The mapping is flexible (the server may
/// carry `modelID` or `id`); see [`map_model_info`].
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct DiscoveredModel {
    #[serde(rename = "providerID")]
    pub provider_id: String,
    #[serde(rename = "modelID")]
    pub model_id: String,
    pub name: Option<String>,
}

/// The discovery outcome (add-file-driven-config D8): the model listing, the
/// server's default model, the location the listing is scoped to, and a
/// warning when the listing degraded (unreachable server / empty-for-entered-
/// dir). Serializes to the pinned response shape `{models, default, location,
/// warning}` — `default`/`location`/`warning` are null when absent.
#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct ModelDiscovery {
    pub models: Vec<DiscoveredModel>,
    pub default: Option<Value>,
    pub location: Option<Value>,
    pub warning: Option<String>,
}

/// The flexible Model.Info → [`DiscoveredModel`] mapping (reviewer note): the
/// provider id from `providerID` (or `provider`), the model id from `modelID`
/// (or `id`), the name from `name`. An entry missing BOTH id shapes is
/// skipped (it cannot be presented or selected); `None` otherwise.
fn map_model_info(value: &Value) -> Option<DiscoveredModel> {
    let provider_id = value
        .get("providerID")
        .or_else(|| value.get("provider"))
        .and_then(Value::as_str)?;
    let model_id = value
        .get("modelID")
        .or_else(|| value.get("id"))
        .and_then(Value::as_str)?;
    let name = value.get("name").and_then(Value::as_str).map(str::to_string);
    Some(DiscoveredModel {
        provider_id: provider_id.to_string(),
        model_id: model_id.to_string(),
        name,
    })
}

/// Minimal percent-encoding for the discovery query value (the directory path):
/// everything except the unreserved set + `/` is escaped, so the bracketed
/// `location[directory]` key and any path character survive the query without
/// breaking the URL. Hand-rolled — the repo keeps its minimal-lock discipline
/// (no new crate for discovery).
fn encode_query_component(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => encoded.push(byte as char),
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    encoded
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

    /// A routing shim for the discovery tests (add-file-driven-config D8): it
    /// loops over connections, answering `/api/model/default` with
    /// `default_response` and everything else with `model_response` (the
    /// envelope is pinned: `{location, data}`).
    fn model_shim(model_response: String, default_response: String) -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("the shim binds an ephemeral port");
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
                let head = String::from_utf8_lossy(&head).into_owned();
                let path = head
                    .lines()
                    .next()
                    .and_then(|line| line.split(' ').nth(1))
                    .unwrap_or_default()
                    .to_string();
                let response = if path.starts_with("/api/model/default") {
                    default_response.clone()
                } else {
                    model_response.clone()
                };
                let _ = stream.write_all(response.as_bytes());
                let _ = stream.flush();
            }
        });
        format!("http://{addr}")
    }

    #[test]
    fn the_model_info_mapping_is_flexible() {
        // providerID + modelID + name.
        let mapped = map_model_info(&json!({"providerID": "p", "modelID": "m", "name": "N"})).unwrap();
        assert_eq!(mapped.provider_id, "p");
        assert_eq!(mapped.model_id, "m");
        assert_eq!(mapped.name.as_deref(), Some("N"));
        // provider + id (the alternate shapes), no name.
        let mapped = map_model_info(&json!({"provider": "p2", "id": "m2"})).unwrap();
        assert_eq!(mapped.provider_id, "p2");
        assert_eq!(mapped.model_id, "m2");
        assert_eq!(mapped.name, None);
        // No id shape at all → skipped (it cannot be presented or selected).
        assert!(map_model_info(&json!({"providerID": "p"})).is_none());
    }

    #[test]
    fn the_query_encoder_escapes_the_risky_characters() {
        assert_eq!(encode_query_component("/srv/kan byte"), "/srv/kan%20byte");
        assert_eq!(encode_query_component("a&b=c"), "a%26b%3Dc");
        assert_eq!(
            encode_query_component("/home/adam/work/kanbyte"),
            "/home/adam/work/kanbyte",
            "path slashes stay readable"
        );
    }

    #[tokio::test]
    async fn discovery_reads_the_pinned_envelope() {
        ensure_crypto_provider();
        let url = model_shim(
            http_response(
                "200 OK",
                r#"{"location":{"directory":"/srv"},"data":[{"providerID":"llama-local","modelID":"qwen4","name":"Qwen4"}]}"#,
            ),
            http_response(
                "200 OK",
                r#"{"location":{},"data":{"providerID":"llama-local","modelID":"default"}}"#,
            ),
        );
        let adapter = OpenCodeAdapter::new(url, Duration::from_secs(2), None, None);

        let discovery = adapter.discover_models(None).await;
        assert_eq!(discovery.models.len(), 1);
        assert_eq!(discovery.models[0].provider_id, "llama-local");
        assert_eq!(discovery.models[0].model_id, "qwen4");
        assert_eq!(discovery.models[0].name.as_deref(), Some("Qwen4"));
        assert_eq!(
            discovery
                .default
                .as_ref()
                .and_then(|d| d.get("modelID"))
                .and_then(Value::as_str),
            Some("default"),
            "the default is read from `data`, never the top level"
        );
        assert_eq!(
            discovery
                .location
                .as_ref()
                .and_then(|l| l.get("directory"))
                .and_then(Value::as_str),
            Some("/srv")
        );
        assert!(discovery.warning.is_none(), "a healthy listing carries no warning");
    }

    #[tokio::test]
    async fn discovery_degrades_gracefully_when_unreachable() {
        ensure_crypto_provider();
        // Port 1: nothing listens — both requests fail, never an error.
        let adapter = OpenCodeAdapter::new("http://127.0.0.1:1", Duration::from_secs(2), None, None);

        let discovery = adapter.discover_models(Some("/srv/kanbyte")).await;
        assert!(discovery.models.is_empty());
        assert!(discovery.default.is_none(), "the default is readable-only");
        assert!(discovery.warning.is_some(), "the unreachable server is reported");
    }

    #[tokio::test]
    async fn discovery_warns_on_an_empty_listing_for_the_entered_dir() {
        ensure_crypto_provider();
        let url = model_shim(
            http_response("200 OK", r#"{"location":{},"data":[]}"#),
            http_response("200 OK", r#"{"location":{},"data":null}"#),
        );
        let adapter = OpenCodeAdapter::new(url, Duration::from_secs(2), None, None);

        let discovery = adapter.discover_models(Some("/no/such/dir")).await;
        assert!(discovery.models.is_empty());
        let warning = discovery.warning.expect("the empty-for-entered-dir warning");
        assert!(
            warning.contains("The model list cannot be retrieved"),
            "the warning is the GENERAL copy (Batch 2 decision 10 — every degradation mode carries the one string): {warning}"
        );
    }

    #[tokio::test]
    async fn discovery_scopes_the_listing_to_the_entered_dir() {
        ensure_crypto_provider();
        // The one-shot shim captures the FIRST request (the listing); the
        // default request then fails to connect (degrades to None — fine).
        let (url, requests) = shim_server(http_response("200 OK", r#"{"location":{},"data":[]}"#));
        let adapter = OpenCodeAdapter::new(url, Duration::from_secs(2), None, None);

        adapter.discover_models(Some("/srv/kanbyte")).await;
        let request = requests.recv().expect("the shim received the listing request");
        assert!(
            request.starts_with("GET /api/model?location%5Bdirectory%5D=/srv/kanbyte "),
            "the listing is scoped to the entered dir: {request}"
        );
    }
}
