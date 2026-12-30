//! The directory-picker endpoint (enforce-config-dependencies Batch F —
//! task 7.2): `POST /api/settings/pick-folder` spawns the platform's NATIVE
//! OS directory dialog server-side (browser-first is NOT POSSIBLE — design.md
//! §Batch F records the verdict) and returns the chosen ABSOLUTE path.
//!
//! HERMETIC SCOPE (the reviewer's NOTE 2 — test hygiene): a REAL dialog can't
//! complete in a runner AND a test host WITH a display would pop one on the
//! owner's screen (blocking until the server-side bound). The mechanism is
//! therefore pinned in two hermetic layers:
//! - the unit tests in `src/infra/picker.rs` (the FAKE picker binary — the
//!   herdr shim's doctrine: success / cancel / missing tool / dialog failure /
//!   timeout + the per-OS ladder dispatch shape), and
//! - the e2e suite's PATH-sanitized server (every rung missing → the graceful
//!   ladder; the legs assert the graceful outcome, never drive a real dialog).
//!
//! The endpoint leg below runs ONLY where no display can appear (headless
//! Linux — the CI/runner shape) and pins the wiring: the route answers with a
//! graceful outcome, never a crash / 5xx. The scoped-token contract (403) is
//! display-agnostic — the middleware refuses BEFORE the handler spawns.

use laravel::Application;
use laravel::testing::prelude::*;

use app::infra::sqlite::agent_tokens::AgentTokenRepository;

/// Fake, non-secret placeholder token carrying ONLY tickets:read (the api_settings precedent).
const READ_ONLY_TOKEN: &str = "fake-test-token-picker-read-only-0000000000000";

#[laravel::test]
async fn the_picker_endpoint_degrades_gracefully_without_a_display(app: Application) {
    // The display guard (NOTE 2): on a host WITH a display (or a non-Linux
    // host — mac/win dialogs always "work"), a real dialog could appear on
    // the owner's screen; the mechanism is pinned hermetically instead (the
    // infra unit tests + the e2e PATH-sanitized server). This leg runs where
    // the ladder can ONLY degrade: headless Linux.
    if !cfg!(target_os = "linux") {
        return;
    }
    if std::env::var_os("DISPLAY").is_some() || std::env::var_os("WAYLAND_DISPLAY").is_some() {
        return;
    }

    // No-bearer ⇒ the HumanUi channel (every scope — G5): the route answers
    // with a GRACEFUL outcome (200 — cancel/unavailable/timed-out are
    // outcomes, never error statuses; the graceful doctrine, decision 23).
    let body = app.post("/api/settings/pick-folder").await.assert_ok().json();
    let outcome = body["outcome"].as_str().expect("the outcome discriminator");
    assert!(
        matches!(outcome, "unavailable" | "cancelled" | "timed_out"),
        "a headless host never SELECTS — got {outcome:?}"
    );
    if outcome != "cancelled" {
        assert!(
            body["message"].is_string(),
            "a degraded outcome carries the graceful message (the manual-input sign-post): {body}"
        );
    }
}

#[laravel::test]
async fn the_picker_endpoint_refuses_an_insufficient_scope_before_any_dialog(app: Application) {
    // Display-agnostic: the scope middleware refuses BEFORE the handler runs
    // (no dialog spawns, no display needed — safe on every host).
    AgentTokenRepository
        .create("picker-read-only", READ_ONLY_TOKEN, vec!["tickets:read".to_string()])
        .await
        .unwrap();

    // Insufficient scope ⇒ 403, no state change (the settings-family contract).
    app.post("/api/settings/pick-folder")
        .token(READ_ONLY_TOKEN)
        .await
        .assert_status(403);
}
