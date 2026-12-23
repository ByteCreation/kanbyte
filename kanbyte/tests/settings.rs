//! add-settings-page task 3.2 — the [`SettingsService`] against the real test
//! DB, reworked for the file tier (add-file-driven-config D4): resolution
//! (kanbyte.env → default, incl. clear-falls-back-to-default), per-key
//! validation dispatch, secret refusal (D5), and the `config_changed` event
//! detail shape (D9).
//!
//! The settings env tier is retired: the test app's kanbyte.env is a unique
//! scratch file (`src/testing.rs`, pre-created empty — first start
//! acknowledged), so a fresh store resolves to the registry DEFAULTS and the
//! retired env tier can't leak in.

use laravel::Application;
use serde_json::{Value, json};

use app::application::event_log::EventLogService;
use app::application::settings::{SettingsService, setting_value_json};
use app::domain::{Actor, SettingKey, SettingSource};

fn err_status(error: &laravel::Error) -> u16 {
    error.status().as_u16()
}

#[laravel::test]
async fn fresh_store_resolves_every_key_to_its_default_tier(_app: Application) {
    let service = SettingsService::new();

    // No file entries: theme has no default value — unset = follow the OS
    // (D3), source `default`.
    let theme = service.resolve(SettingKey::Theme).await.unwrap();
    assert_eq!(theme.value, None);
    assert_eq!(theme.source, SettingSource::Default);

    // The gate: the registry default (false — the cost gate).
    let live_spawn = service.resolve(SettingKey::LiveSpawn).await.unwrap();
    assert_eq!(live_spawn.value.as_deref(), Some("false"));
    assert_eq!(live_spawn.source, SettingSource::Default);

    // The secret: never read (D5) — valueless from the env tier, where it
    // lives (the one key that keeps the env source).
    let secret = service.resolve(SettingKey::OpencodePassword).await.unwrap();
    assert_eq!(secret.value, None);
    assert_eq!(secret.source, SettingSource::Env);

    // Every key resolves; the registry is fully served.
    assert_eq!(service.all().await.unwrap().len(), SettingKey::ALL.len());
}

#[laravel::test]
async fn the_file_entry_wins_and_clearing_restores_the_default_tier(_app: Application) {
    let service = SettingsService::new();
    assert!(!service.live_spawn().await.unwrap(), "the registry default");

    service
        .set(SettingKey::LiveSpawn, "true", Actor::HumanUi)
        .await
        .unwrap();
    assert!(service.live_spawn().await.unwrap(), "the file entry wins (D4)");
    assert_eq!(
        service.resolve(SettingKey::LiveSpawn).await.unwrap().source,
        SettingSource::File
    );

    service.clear(SettingKey::LiveSpawn, Actor::HumanUi).await.unwrap();
    assert!(!service.live_spawn().await.unwrap(), "clear falls back to default");
    assert_eq!(
        service.resolve(SettingKey::LiveSpawn).await.unwrap().source,
        SettingSource::Default
    );
}

#[laravel::test]
async fn per_key_validation_refuses_invalid_values_with_422(_app: Application) {
    let service = SettingsService::new();

    let cases: [(SettingKey, &str); 9] = [
        (SettingKey::Theme, "nope"),
        (SettingKey::LiveSpawn, "yes"),
        (SettingKey::HighThinking, "1"),
        (SettingKey::HeartbeatTimeoutSeconds, "0"),
        (SettingKey::StallTimeoutSeconds, "-5"),
        (SettingKey::OpencodeModel, "no-slash"),
        (SettingKey::OpencodeApiUrl, "ftp://example.dev"),
        (SettingKey::HerdrBin, "   "),
        // add-file-driven-config D7: the docroot must be absolute.
        (SettingKey::ProjectDir, "relative/path"),
    ];
    for (key, value) in cases {
        let error = service.set(key, value, Actor::HumanUi).await.unwrap_err();
        assert_eq!(
            err_status(&error),
            422,
            "{} = {value:?} must be refused 422",
            key.as_str()
        );
        assert!(error.to_string().contains("invalid value"), "{}", error);
    }

    // The refusals stored nothing.
    assert!(
        service
            .all()
            .await
            .unwrap()
            .iter()
            .all(|resolved| resolved.source != SettingSource::File)
    );
}

#[laravel::test]
async fn secret_keys_are_refused_structurally(_app: Application) {
    let service = SettingsService::new();
    let key = SettingKey::OpencodePassword;

    // D5: PUT/DELETE on a secret key is a 404 — not configurable, period.
    let put = service.set(key, "whatever", Actor::HumanUi).await.unwrap_err();
    assert_eq!(err_status(&put), 404);
    let delete = service.clear(key, Actor::HumanUi).await.unwrap_err();
    assert_eq!(err_status(&delete), 404);

    // And the value is never stored or served.
    assert_eq!(service.resolve(key).await.unwrap().value, None);
}

#[laravel::test]
async fn set_and_clear_emit_the_config_changed_audit(_app: Application) {
    let service = SettingsService::new();
    let events = EventLogService::new();

    service.set(SettingKey::Theme, "dark", Actor::HumanUi).await.unwrap();
    service.clear(SettingKey::Theme, Actor::OverseerAgent).await.unwrap();

    let logged: Vec<_> = events
        .all_events()
        .await
        .unwrap()
        .into_iter()
        .filter(|event| event.kind == "config_changed")
        .collect();
    assert_eq!(logged.len(), 2, "one event per change (D9)");

    // Ticketless (system-scoped, like stage_prompt_version_appended).
    assert!(logged.iter().all(|event| event.ticket_reference.is_empty()));
    assert!(logged.iter().all(|event| event.stage.is_none()));

    let set_detail: Value = serde_json::from_str(&logged[0].detail).unwrap();
    assert_eq!(
        set_detail,
        json!({
            "key": "theme",
            "old_value": null,
            "new_value": "dark",
            "old_source": "default",
            "new_source": "file",
        }),
        "the D9 wire shape"
    );
    assert_eq!(logged[0].actor, "human-UI", "actor = the request channel");

    let clear_detail: Value = serde_json::from_str(&logged[1].detail).unwrap();
    assert_eq!(
        clear_detail,
        json!({
            "key": "theme",
            "old_value": "dark",
            "new_value": null,
            "old_source": "file",
            "new_source": "default",
        })
    );
    assert_eq!(logged[1].actor, "Overseer-Agent");
}

#[laravel::test]
async fn typed_values_carry_the_registry_types(_app: Application) {
    let service = SettingsService::new();

    service
        .set(SettingKey::LiveSpawn, "true", Actor::HumanUi)
        .await
        .unwrap();
    assert!(service.live_spawn().await.unwrap());

    service
        .set(SettingKey::HeartbeatTimeoutSeconds, "45", Actor::HumanUi)
        .await
        .unwrap();
    assert_eq!(
        service.heartbeat_timeout().await.unwrap(),
        std::time::Duration::from_secs(45)
    );

    service
        .set(SettingKey::HerdrBin, "/opt/herdr/bin", Actor::HumanUi)
        .await
        .unwrap();
    assert_eq!(service.herdr_bin().await.unwrap(), "/opt/herdr/bin");

    service
        .set(SettingKey::OpencodeModel, "llama-local/qwen4", Actor::HumanUi)
        .await
        .unwrap();
    assert_eq!(
        service.opencode_model().await.unwrap().as_deref(),
        Some("llama-local/qwen4")
    );

    // The wire typing: booleans as booleans, seconds as numbers (D2).
    assert_eq!(setting_value_json(SettingKey::LiveSpawn, Some("true")), json!(true));
    assert_eq!(
        setting_value_json(SettingKey::HeartbeatTimeoutSeconds, Some("300")),
        json!(300)
    );
    assert_eq!(setting_value_json(SettingKey::Theme, Some("dark")), json!("dark"));
    assert_eq!(setting_value_json(SettingKey::Theme, None), json!(null));
    assert_eq!(setting_value_json(SettingKey::OpencodePassword, None), json!(null));
}
