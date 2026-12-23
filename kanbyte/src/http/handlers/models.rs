//! Model discovery handler (add-file-driven-config D8): `GET /api/models`
//! proxies the OpenCode server's model listing + default through kanbyte, so
//! the browser never holds the server password and never calls OpenCode
//! directly (the D5 secret discipline extends to discovery).
//!
//! The listing is scoped to the resolved `project_dir` (the working context the
//! agents will run in); unset → the server default location. The wizard passes
//! the ENTERED directory + endpoint explicitly (query params — not yet saved);
//! the Settings page picker omits them and reads the resolved settings. The
//! graceful ladder lives in the discovery client (unreachable/empty → empty
//! list + default-if-readable + a warning — never an error).

use laravel::prelude::*;
use serde_json::Value;

use crate::application::settings::SettingsService;
use crate::infra::opencode::OpenCodeAdapter;

/// The discovery query (add-file-driven-config D8): the wizard's step 2 passes
/// the entered `directory` + `api_url` explicitly (not yet saved); the Settings
/// page picker omits both and reads the resolved settings.
#[laravel::query]
pub struct ModelQuery {
    pub directory: Option<String>,
    pub api_url: Option<String>,
}

/// `GET /api/models[?directory=…&api_url=…]` — `{models, default, location,
/// warning}` (D8). `settings:read` scoped (the route attaches the scope).
pub async fn index(Query(params): Query<ModelQuery>) -> laravel::Result<Json<Value>> {
    let settings = SettingsService::new();

    // The endpoint: the entered one when the wizard passes it, else the
    // resolved setting (kanbyte.env → default, read per use).
    let api_url = match params.api_url.filter(|value| !value.trim().is_empty()) {
        Some(url) => url,
        None => settings.opencode_api_url().await?,
    };
    // The scope: the entered directory when present, else the resolved
    // project_dir (unset → the server default location).
    let directory = match params.directory.filter(|value| !value.trim().is_empty()) {
        Some(dir) => Some(dir),
        None => settings.project_dir().await?,
    };

    // The password stays env-only (read inside `from_resolved`); the timeout
    // stays config-tier. No model override — discovery lists, it does not pin.
    let adapter = OpenCodeAdapter::from_resolved(api_url, None);
    let discovery = adapter.discover_models(directory.as_deref()).await;

    Ok(Json(serde_json::to_value(&discovery).map_err(|error| {
        laravel::abort_with(500, format!("model discovery serialization failed: {error}"))
    })?))
}
