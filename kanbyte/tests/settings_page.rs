//! add-settings-page task 6.1/6.3 — the web surface: `GET /settings` renders
//! the Inertia `Settings` page with the server-resolved props (the SAME
//! assembly `GET /api/settings` serves — decision 9), and the theme head
//! script renders the SERVER-SIDE theme (D3): the db override when set,
//! null (= follow the OS) when unset — `localStorage` is gone.

use laravel::Application;
use laravel::testing::prelude::*;

use app::application::settings::SettingsService;
use app::domain::{Actor, SettingKey};

#[laravel::test]
async fn the_settings_page_renders_every_registry_item_resolved(app: Application) {
    app.get("/settings")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings")
        .has_count("settings", 11)
        // Registry order: theme first, the secret at 8, the Agents-group item
        // at 9, and live_spawn (the Developer group — add-developer-section-
        // deep-links D1) appended LAST: Developer renders as the last nav
        // section, the existing sections keep their positions.
        .equals("settings.0.key", "theme")
        .equals("settings.0.group", "Appearance")
        .equals("settings.0.value", json!(null))
        .equals("settings.0.source", "default")
        .equals("settings.8.key", "opencode_password")
        .equals("settings.8.secret", json!(true))
        .equals("settings.8.value", json!(null))
        .equals("settings.9.key", "agent.default_assigned")
        .equals("settings.9.group", "Agents")
        .equals("settings.9.type", "choice")
        .equals("settings.9.value", json!(null))
        .equals("settings.10.key", "live_spawn")
        .equals("settings.10.group", "Developer");
}

#[laravel::test]
async fn the_settings_page_reflects_the_db_override(app: Application) {
    SettingsService::new()
        .set(SettingKey::Theme, "dark", Actor::HumanUi)
        .await
        .unwrap();

    app.get("/settings")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings")
        .equals("settings.0.value", "dark")
        .equals("settings.0.source", "db");
}

#[laravel::test]
async fn the_head_script_renders_the_server_side_theme(app: Application) {
    // No override: the server-rendered value is null — the head script falls
    // back to the OS preference (D3: db override → prefers-color-scheme →
    // light). The board page's root view carries the blocking script (the
    // `js` filter emits the script-safe `JSON.parse(...)` form).
    app.get("/")
        .await
        .assert_ok()
        .assert_see("var theme = JSON.parse(`null`);");

    // The db override renders server-side (the FOUC-safe dark-before-paint
    // path — board-ui add-settings-page).
    SettingsService::new()
        .set(SettingKey::Theme, "dark", Actor::HumanUi)
        .await
        .unwrap();
    app.get("/")
        .await
        .assert_ok()
        .assert_see("var theme = JSON.parse(`\\u0022dark\\u0022`);");

    // Clearing restores the null (follow-OS) render.
    SettingsService::new()
        .clear(SettingKey::Theme, Actor::HumanUi)
        .await
        .unwrap();
    app.get("/")
        .await
        .assert_ok()
        .assert_see("var theme = JSON.parse(`null`);");
}

#[laravel::test]
async fn the_head_script_no_longer_reads_client_storage(app: Application) {
    // D3: the theme no longer lives in client storage — the head script
    // renders the server value, so it never reads localStorage (the retired
    // `kanbyte-theme` key may only survive in the migration note).
    let body = app.get("/").await.assert_ok().text();
    assert!(
        !body.contains("localStorage.getItem"),
        "the head script must not read client storage any more"
    );
    assert!(
        body.contains("var theme = JSON.parse("),
        "the server-rendered theme is in the head script"
    );
}
