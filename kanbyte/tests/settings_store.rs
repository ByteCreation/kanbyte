//! add-settings-page task 2.2 — the sqlite settings adapter against a real
//! test DB: the domain [`SettingsRepository`](app::domain::SettingsRepository)
//! contract (the same four behaviors the in-module trait tests pin with the
//! in-memory fake) reproduced against the `settings` table.
//!
//! Secrets never appear here: the adapter is key-agnostic storage (D5 — the
//! service refuses secret keys structurally before the store is reached), so
//! these tests only exercise plain override keys.

use laravel::Application;

use app::domain::{SettingOverride, SettingsRepository};
use app::infra::sqlite::settings::SqliteSettingsRepository;

#[laravel::test]
async fn set_get_round_trips_the_override(_app: Application) {
    let store = SqliteSettingsRepository;

    store.set_override("theme", "dark", "human-UI").await.unwrap();

    assert_eq!(store.get_override("theme").await.unwrap(), Some("dark".to_string()));
    assert_eq!(
        store.list_overrides().await.unwrap(),
        [SettingOverride {
            key: "theme".to_string(),
            value: "dark".to_string(),
            updated_by: "human-UI".to_string(),
        }],
        "the list carries the override's write stamp"
    );
}

#[laravel::test]
async fn set_upserts_in_place(_app: Application) {
    let store = SqliteSettingsRepository;

    store
        .set_override("live_spawn", "true", "Overseer-Agent")
        .await
        .unwrap();
    store.set_override("live_spawn", "false", "human-UI").await.unwrap();

    assert_eq!(
        store.get_override("live_spawn").await.unwrap(),
        Some("false".to_string())
    );
    assert_eq!(
        store.list_overrides().await.unwrap().len(),
        1,
        "the second write updates the row, it does not add one"
    );
}

#[laravel::test]
async fn clear_falls_back_to_no_override(_app: Application) {
    let store = SqliteSettingsRepository;
    store
        .set_override("heartbeat_timeout_seconds", "60", "human-UI")
        .await
        .unwrap();

    store.clear_override("heartbeat_timeout_seconds").await.unwrap();

    assert_eq!(store.get_override("heartbeat_timeout_seconds").await.unwrap(), None);
    assert!(store.list_overrides().await.unwrap().is_empty());
    // Clearing a key with no override is a no-op, not an error.
    store.clear_override("heartbeat_timeout_seconds").await.unwrap();
    assert!(store.list_overrides().await.unwrap().is_empty());
}

#[laravel::test]
async fn unknown_keys_simply_have_no_override(_app: Application) {
    let store = SqliteSettingsRepository;
    store.set_override("theme", "light", "human-UI").await.unwrap();

    // Key-agnostic storage: an unknown key reads as no override, clearing it
    // is a no-op — key knowledge lives in the registry (D7).
    assert_eq!(store.get_override("agent.avatar").await.unwrap(), None);
    store.clear_override("agent.avatar").await.unwrap();
    assert_eq!(store.list_overrides().await.unwrap().len(), 1);
}

#[laravel::test]
async fn list_is_key_ordered(_app: Application) {
    let store = SqliteSettingsRepository;
    store.set_override("theme", "dark", "human-UI").await.unwrap();
    store.set_override("live_spawn", "true", "human-UI").await.unwrap();
    store
        .set_override("herdr_bin", "/opt/herdr", "Overseer-Agent")
        .await
        .unwrap();

    let keys: Vec<String> = store
        .list_overrides()
        .await
        .unwrap()
        .into_iter()
        .map(|row| row.key)
        .collect();
    assert_eq!(
        keys,
        ["herdr_bin", "live_spawn", "theme"],
        "the page lists overrides in key order"
    );
}
