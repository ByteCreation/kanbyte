use laravel::console::{Choice, Console, command};
use serde_json::Value;

use crate::application::settings::{SettingsService, env_secret_status};
use crate::domain::{Actor, SettingKey};
use crate::infra::opencode::OpenCodeAdapter;

/// The choice-menu sentinels (the model prompt): manual entry + the unset
/// fallback (the server default applies at spawn — never a dead end).
const MODEL_MANUAL: &str = "<manual>";
const MODEL_UNSET: &str = "<unset>";

/// `kanbyte:setup` — the CLI mirror of the first-start wizard (add-file-driven-config
/// D6): the SAME min set (project_dir + opencode_api_url + opencode_model via
/// discovery), existing values prefilled, the same discovery, the SAME atomic
/// write-through path (`SettingsService::set` — validation + write + the
/// `config_changed` audit), idempotent on re-run (an update path). Secrets
/// (OPENCODE_PASSWORD / KANBYTE_SEED_TOKEN) are WARNED-ABOUT, never collected
/// (D5 — env-only); `live_spawn` STAYS OFF (the cost gate is an explicit later
/// opt-in — the command never flips it).
#[command("kanbyte:setup")]
async fn setup(console: &mut Console) -> laravel::Result<()> {
    let settings = SettingsService::new();
    // The one-shot migration runs first (D4): the dev instance's db overrides
    // / env settings keys land in kanbyte.env BEFORE the prompts prefill from
    // them — the re-run path sees the seeded values.
    settings.ensure_first_start().await?;

    console.line("Kanbyte setup — the min config set (the same doors as the /setup wizard).");

    // 1. project_dir — REQUIRED: without a docroot the spawn steering is
    //    undefined (the connection header has no working root to give).
    let project_dir = console
        .ask("Project directory (where agent work outputs)")
        .default(settings.project_dir().await?.unwrap_or_default())
        .required(true)
        .validate(|value: &String| SettingKey::ProjectDir.validate(value))
        .await?;
    settings
        .set(SettingKey::ProjectDir, project_dir.trim(), Actor::Auto)
        .await?;

    // 2. opencode_api_url — REQUIRED: the built-in default is node-specific;
    //    without the real endpoint, message delivery + spawn fail.
    let api_url = console
        .ask("OpenCode endpoint (API URL)")
        .default(settings.opencode_api_url().await?)
        .required(true)
        .validate(|value: &String| SettingKey::OpencodeApiUrl.validate(value))
        .await?;
    settings
        .set(SettingKey::OpencodeApiUrl, api_url.trim(), Actor::Auto)
        .await?;

    // 3. opencode_model — via discovery (the same proxy client the wizard
    //    rides; the password stays env-only). The listing is scoped to the
    //    entered project_dir (aligning discovery with the working context).
    //    Batch 2 (decision 10): the warning is the ONE general copy — the
    //    choice-menu sentinels below carry the manual-entry sign-post (no
    //    doubling, decision 11); a re-run is the CLI's retry path.
    let existing_model = settings.opencode_model().await?;
    let adapter = OpenCodeAdapter::from_resolved(api_url.trim().to_string(), None);
    let discovery = adapter.discover_models(Some(project_dir.trim())).await;
    if let Some(warning) = &discovery.warning {
        console.line(format!("discovery: {warning}"));
    }

    let pins: Vec<String> = discovery
        .models
        .iter()
        .map(|model| format!("{}/{}", model.provider_id, model.model_id))
        .collect();
    let mut choices: Vec<Choice<String>> = discovery
        .models
        .iter()
        .zip(&pins)
        .map(|(model, pin)| {
            let label = match &model.name {
                Some(name) => format!("{pin} — {name}"),
                None => pin.clone(),
            };
            Choice::new(pin.clone(), label)
        })
        .collect();
    // The server default (readable-only) joins the list when not already there.
    let default_pin = default_model_pin(discovery.default.as_ref());
    if let Some(pin) = &default_pin
        && !pins.contains(pin)
    {
        choices.push(Choice::new(pin.clone(), format!("{pin} — server default")));
    }
    choices.push(Choice::new(
        MODEL_MANUAL.to_string(),
        "Type providerID/modelID manually",
    ));
    choices.push(Choice::new(
        MODEL_UNSET.to_string(),
        "Leave unset — the server default applies at spawn",
    ));

    // The default: the existing pin when it's among the choices (the re-run
    // path keeps it), else the unset fallback.
    let default = existing_model
        .as_ref()
        .filter(|model| pins.contains(model) || Some(model.as_str()) == default_pin.as_deref())
        .cloned()
        .unwrap_or_else(|| MODEL_UNSET.to_string());
    let picked = console.choice("Model (discovered)", choices).default(default).await?;

    match picked.as_str() {
        MODEL_MANUAL => {
            let pin = console
                .ask("Model pin (providerID/modelID)")
                .default(existing_model.unwrap_or_default())
                .required(true)
                .validate(|value: &String| SettingKey::OpencodeModel.validate(value))
                .await?;
            settings.set(SettingKey::OpencodeModel, pin.trim(), Actor::Auto).await?;
        }
        MODEL_UNSET => {
            // Leave unset: clear any previous entry (the idempotent re-run
            // path — an empty entry would read as unset anyway, but the file
            // stays clean).
            settings.clear(SettingKey::OpencodeModel, Actor::Auto).await?;
            console.line("Model left unset — the server default applies at spawn.");
        }
        pin => {
            settings.set(SettingKey::OpencodeModel, pin, Actor::Auto).await?;
        }
    }

    // The secret warnings + the cost-gate note (D6 — warned about, never
    // collected; live_spawn stays OFF unless already on).
    let secrets = env_secret_status();
    if !secrets.opencode_password_set {
        console.line(
            "warning: OPENCODE_PASSWORD is unset — spawn auth fails closed (the OpenCode server \
             rejects unauthenticated calls). Set it in the environment.",
        );
    }
    if !secrets.kanbyte_seed_token_set {
        console.line(
            "warning: KANBYTE_SEED_TOKEN is unset — spawned agents can't authenticate with the \
             Kanbyte API. Set it in the environment.",
        );
    }
    if !secrets.opencode_password_set || !secrets.kanbyte_seed_token_set {
        console.line("Secrets are env-only — setup never collects them into kanbyte.env.");
    }
    console.line("live_spawn stays OFF — the cost gate is an explicit later opt-in (Settings → Developer).");
    console.success("Kanbyte setup complete — kanbyte.env written.");
    Ok(())
}

/// The server default's pin from the discovery's raw default object (the same
/// flexible Model.Info shapes the proxy maps: `providerID`/`provider` +
/// `modelID`/`id`); None when unreadable.
fn default_model_pin(default: Option<&Value>) -> Option<String> {
    let value = default?;
    let provider = value
        .get("providerID")
        .or_else(|| value.get("provider"))
        .and_then(Value::as_str)?;
    let model = value
        .get("modelID")
        .or_else(|| value.get("id"))
        .and_then(Value::as_str)?;
    Some(format!("{provider}/{model}"))
}
