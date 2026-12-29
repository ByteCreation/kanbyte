//! Settings handlers (add-settings-page D2/D5): the parity surface over the
//! [`SettingsService`] — the SAME door for the UI and agents (decision 9).
//!
//! - `GET /api/settings` — every registry item resolved (effective value,
//!   source, validation, take-effect); secrets valueless.
//! - `PUT /api/settings/{key}` — body `{value}`; 404 unknown/secret key, 422
//!   invalid value.
//! - `DELETE /api/settings/{key}` — clears the override (falls back to
//!   env/default); 404 unknown/secret key.
//!
//! Unknown AND secret keys are 404 (a secret is not a configurable setting —
//! D5, not a 422). The actor comes from the request's authenticated channel
//! (the scoped-token middleware's context), so every write is audited with
//! the request's channel (`config_changed`, D9).

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::application::settings::{SettingsService, setting_value_json};
use crate::domain::{ResolvedSetting, SettingKey};
use crate::http::middleware::authenticated_actor;

/// `PUT /api/settings/{key}` input: the candidate override value (the
/// registry's per-key validation is the value contract — the service
/// dispatches it, 422 with the key's rules as the reason).
#[laravel::input]
#[validate(anyone)]
pub struct UpdateSetting {
    #[validate(required)]
    pub value: String,
}

/// The D2 wire shape: metadata + the resolved effective value. Secrets carry
/// `secret: true` and NO value (D5 — the value is never read, so it is never
/// serialized). `group_description` is the group's pane helper text
/// (redesign-settings-page D2), null when the group carries none. Shared with
/// the settings page handler (one assembly, two doors — decision 9).
pub(crate) fn setting_json(resolved: &ResolvedSetting) -> Value {
    let key = resolved.key;
    json!({
        "key": key.as_str(),
        "group": key.group(),
        "group_description": SettingKey::group_description(key.group()),
        "label": key.label(),
        "description": key.description(),
        "type": key.value_type().as_str(),
        "validation": key.validation(),
        "value": setting_value_json(key, resolved.value.as_deref()),
        "source": resolved.source.as_str(),
        "env_default": setting_value_json(key, key.default_value()),
        "takes_effect": key.takes_effect(),
        "secret": key.is_secret(),
        // The essential-config membership (enforce-config-dependencies Batch
        // E): the Settings page pins the essential-carrying group(s) to the
        // TOP of the nav + carries the amber "has to be filled in" note on
        // unset essential rows — data-driven off this additive field (the
        // set grows → both follow; decision 15/16).
        "essential": key.is_essential(),
    })
}

/// `GET /api/settings` — every registry item, resolved (db → env → default,
/// read now — D1/D2).
pub async fn index() -> laravel::Result<Json<Value>> {
    let settings = SettingsService::new().all().await?;
    Ok(Json(json!({
        "settings": settings.iter().map(setting_json).collect::<Vec<_>>(),
    })))
}

/// `PUT /api/settings/{key}` — upserts the override and audits it (D9).
pub async fn store(Params(key): Params<String>, Valid(input): Valid<UpdateSetting>) -> laravel::Result<Json<Value>> {
    let actor = authenticated_actor()?;
    let setting = parse_setting_key(&key)?;
    let resolved = SettingsService::new().set(setting, &input.value, actor).await?;
    Ok(Json(json!({ "setting": setting_json(&resolved) })))
}

/// `DELETE /api/settings/{key}` — clears the override (the resolution falls
/// back to env/default) and audits the transition (D9).
pub async fn destroy(Params(key): Params<String>) -> laravel::Result<Json<Value>> {
    let actor = authenticated_actor()?;
    let setting = parse_setting_key(&key)?;
    let resolved = SettingsService::new().clear(setting, actor).await?;
    Ok(Json(json!({ "setting": setting_json(&resolved) })))
}

/// Unknown keys are 404 — the registry is the key vocabulary (the reserved
/// `agent.*` namespace included, D6). Secret keys parse fine and are refused
/// by the service (404 — D5).
fn parse_setting_key(key: &str) -> laravel::Result<SettingKey> {
    SettingKey::parse(key).ok_or_else(|| laravel::abort_with(404, format!("unknown setting {key}")))
}
