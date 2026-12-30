//! The directory-picker handler (enforce-config-dependencies Batch F):
//! `POST /api/settings/pick-folder` — the folder-icon button beside the
//! project_dir inputs (the guidance dialog + the Project section row) spawns
//! the platform's NATIVE OS directory dialog server-side and returns the
//! chosen ABSOLUTE path (POPULATE, NOT auto-save — the owner still presses
//! Save). Browser-first is NOT POSSIBLE (a universal security limitation —
//! design.md §Batch F records the tried-then-rejected verdict).
//!
//! A focused sub-resource module (the `settings_flush` precedent — a non-CRUD
//! operation on the settings family; `settings.rs` stays the CRUD surface).
//! The security framing + the LOCAL-BROWSING premise (the dialog appears on
//! the SERVER HOST's display — faithful when browser + server share a host)
//! live in `crate::infra::picker`.

use laravel::prelude::*;
use serde_json::Value;

use crate::infra::picker;

/// `POST /api/settings/pick-folder` — the native directory dialog; the
/// outcome rides `{outcome, path?, message?}` (ALL 200 — the graceful
/// doctrine: cancel/unavailable/timed-out are outcomes, never error statuses;
/// decision 23). `settings:write` scoped (the route attaches the scope — the
/// settings-adjacent affordance, the flush-cache precedent). No audit — a
/// picker result is not a settings change (the save that follows rides
/// `config_changed`).
pub async fn pick_folder() -> laravel::Result<Json<Value>> {
    let outcome = picker::pick_directory();
    Ok(Json(picker::outcome_json(&outcome)))
}
