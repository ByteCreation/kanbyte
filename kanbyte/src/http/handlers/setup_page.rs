//! The first-start setup wizard handler (add-file-driven-config D6): renders
//! the Inertia `Setup` page while kanbyte.env is MISSING (the first-start
//! marker — the redirect middleware sends web requests here), and carries the
//! skip acknowledgment.
//!
//! Thin client (design decision 9): the props are assembled through the SAME
//! [`SettingsService`] the parity endpoints use; the wizard's writes go through
//! the parity settings endpoints (`PUT /api/settings/{key}` — one write per
//! changed key, the same audit), and discovery through `GET /api/models`. The
//! page carries no UI-only state and no secret collection (D5: the env secrets
//! are WARNED-ABOUT, never collected into the file).

use laravel::http::Redirect;
use laravel::inertia::{self, Page, props};
use std::collections::BTreeMap;

use crate::application::settings::{SettingsService, env_secret_status};
use crate::infra::conf;

/// `GET /setup` — the first-start wizard. Props:
///
/// - `project_dir` / `opencode_api_url` / `opencode_model` — the existing
///   values (prefills; null when unset).
/// - `kanbyte_api_base` — the header's callback endpoint, PREFILLED-NOT-COLLECTED
///   (surfaced for review; the wizard never writes it).
/// - `live_spawn` — the current cost-gate state (the wizard's note: it stays
///   OFF unless already on — the wizard never flips it).
/// - `secrets` — the env-secret STATUS (D6 — warned about, never collected):
///   `{opencode_password_set, kanbyte_seed_token_set}`.
pub async fn show() -> laravel::Result<Page> {
    let settings = SettingsService::new();
    Ok(inertia::render(
        "Setup",
        props! {
            project_dir => settings.project_dir().await?,
            opencode_api_url => settings.opencode_api_url().await?,
            opencode_model => settings.opencode_model().await?,
            kanbyte_api_base => settings.kanbyte_api_base().await?,
            live_spawn => settings.live_spawn().await?,
            secrets => env_secret_status(),
        },
    ))
}

/// `GET /setup/skip` — the skip acknowledgment (D6): writes the (empty)
/// kanbyte.env so the first-start redirect stops — the board is NEVER
/// hard-gated; agent readiness stays owned by the `live_spawn` gate. A GET
/// (Inertia navigates here like any link): the write is idempotent (the
/// header-only file re-writes as-is) and carries no user input.
pub async fn skip() -> laravel::Result<Redirect> {
    conf::write_entries(&BTreeMap::new())
        .map_err(|error| laravel::abort_with(500, format!("kanbyte.env write failed: {error}")))?;
    Ok(Redirect::to("/"))
}
