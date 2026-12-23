//! The flush-cache handler (add-file-driven-config D3/D8): `POST
//! /api/settings/flush-cache` re-reads kanbyte.env into the process-wide
//! config cache — the manual refresh for hand-edited files (the cache is
//! read-once, so a hand edit only reaches the running app through a flush;
//! there is no file watcher). The report `{reloaded, warnings}` — flush NEVER
//! hard-fails (a missing file reports `reloaded: false` + a warning; corrupt
//! lines warn and skip).
//!
//! A focused sub-resource module (the house pattern for a non-CRUD operation
//! on a resource — `settings.rs` stays the CRUD surface).

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::infra::conf;

/// `POST /api/settings/flush-cache` — re-reads kanbyte.env into the cache and
/// reports `{reloaded, warnings}`. `settings:write` scoped (the route attaches
/// the scope). No audit — a flush is a cache refresh, not a settings change.
pub async fn flush_cache() -> laravel::Result<Json<Value>> {
    let report = conf::flush();
    Ok(Json(json!({
        "reloaded": report.reloaded,
        "warnings": report.warnings,
    })))
}
