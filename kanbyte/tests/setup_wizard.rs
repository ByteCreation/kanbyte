//! First-start onboarding (add-file-driven-config D6): the soft-gate redirect
//! (kanbyte.env MISSING → web requests redirect to /setup — excluded: /setup,
//! /up, assets), the skip acknowledgment (writes the empty file → the redirect
//! stops; the board is never hard-gated), the /setup wizard page render, and
//! the `kanbyte:setup` CLI mirror (the min set written, the prefill, the
//! idempotent re-run).
//!
//! The first-start fixtures point the scratch kanbyte.env at a NON-created
//! path (`configure_without_conf`); the fresh test db + the test process env
//! carry nothing to seed, so the first-start state stands (the one-shot
//! migration's seeding paths are unit-tested in `application::settings`).

use laravel::Application;
use laravel::testing::prelude::*;

use app::testing::{configure_with_conf, configure_without_conf};

/// The first-start app: the scratch kanbyte.env is NOT pre-created (the file
/// is the first-start marker — D6).
fn app_first_start() -> Application {
    configure_without_conf().create()
}

/// An app carrying an existing min set — the CLI prefill/re-run fixture.
fn app_with_min_set() -> Application {
    configure_with_conf(
        "project_dir = /srv/existing\nopencode_api_url = http://127.0.0.1:4096\nopencode_model = llama-local/qwen4\n",
    )
    .create()
}

#[laravel::test(app = app_first_start)]
async fn a_missing_kanbyte_env_redirects_web_requests_to_setup(app: Application) {
    // The board redirects to the wizard (the soft gate).
    app.get("/").await.assert_redirect_to("/setup");
    // The wizard itself is reachable (excluded — the gate must never trap the
    // escape hatch) and renders the Setup page.
    app.get("/setup").await.assert_inertia().component("Setup");
    // The health endpoint stays up (excluded).
    app.get("/up").await.assert_ok();
}

#[laravel::test(app = app_first_start)]
async fn skip_writes_the_file_and_stops_the_redirect(app: Application) {
    let conf_path = app::infra::conf::path();
    assert!(!conf_path.exists(), "the first-start state: no file yet");

    // Skip acknowledges first start: the (empty) file lands, the redirect
    // stops, the board is usable (never hard-gated).
    app.get("/setup/skip").await.assert_redirect_to("/");
    assert!(conf_path.exists(), "skip wrote kanbyte.env");
    app.get("/").await.assert_ok();
}

#[laravel::test]
async fn an_existing_kanbyte_env_never_redirects(app: Application) {
    // The default test app pre-creates the scratch file — the gate stays out
    // of the way (the dev instance's migration-seeded file behaves the same).
    app.get("/").await.assert_ok();
    app.get("/settings").await.assert_ok();
}

// --- The CLI mirror (`kanbyte:setup`, task 5.2) ---------------------------

#[laravel::test]
async fn the_setup_command_writes_the_min_set(app: Application) {
    let conf_path = app::infra::conf::path();

    // The endpoint is a refused port (hermetic — discovery degrades
    // gracefully, never a dead end); the model choice takes the unset
    // fallback (the unreachable listing carries no pins).
    app.command("kanbyte:setup")
        .expects_question("Project directory (where agent work outputs)", "/srv/kanbyte")
        .expects_question("OpenCode endpoint (API URL)", "http://127.0.0.1:1")
        .expects_choice("Model (discovered)", "<unset>")
        .await
        .assert_successful();

    let text = std::fs::read_to_string(&conf_path).expect("kanbyte.env written");
    assert!(text.contains("project_dir = /srv/kanbyte"), "{text}");
    assert!(text.contains("opencode_api_url = http://127.0.0.1:1"), "{text}");
    assert!(!text.contains("opencode_model"), "unset leaves no entry: {text}");
}

#[laravel::test(app = app_with_min_set)]
async fn the_setup_command_prefills_and_updates_idempotently(app: Application) {
    let conf_path = app::infra::conf::path();

    // Empty answers accept the defaults (the prefill): the existing values
    // stand; the model choice defaults to unset when its pin isn't among the
    // (unreachable-server) choices — the stale pin clears.
    app.command("kanbyte:setup")
        .expects_question("Project directory (where agent work outputs)", "")
        .expects_question("OpenCode endpoint (API URL)", "")
        .expects_choice("Model (discovered)", "<unset>")
        .await
        .assert_successful();

    let text = std::fs::read_to_string(&conf_path).expect("kanbyte.env intact");
    assert!(
        text.contains("project_dir = /srv/existing"),
        "the prefill stands: {text}"
    );
    assert!(text.contains("opencode_api_url = http://127.0.0.1:4096"), "{text}");
    assert!(!text.contains("opencode_model"), "unset cleared the stale pin: {text}");

    // The idempotent re-run: scripted values UPDATE the file (the update
    // path — no duplicate entries, no drift).
    app.command("kanbyte:setup")
        .expects_question("Project directory (where agent work outputs)", "/srv/updated")
        .expects_question("OpenCode endpoint (API URL)", "http://127.0.0.1:2")
        .expects_choice("Model (discovered)", "<unset>")
        .await
        .assert_successful();

    let text = std::fs::read_to_string(&conf_path).expect("kanbyte.env rewritten");
    assert!(text.contains("project_dir = /srv/updated"), "the update stands: {text}");
    assert!(text.contains("opencode_api_url = http://127.0.0.1:2"), "{text}");
    assert_eq!(
        text.matches("project_dir").count(),
        1,
        "the re-run updated the entry, it did not add one: {text}"
    );
}
