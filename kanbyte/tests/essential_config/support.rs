//! Essential-config seeding for the ticket-creation gate
//! (enforce-config-dependencies): the ticket door refuses while essential
//! config (`SettingKey::ESSENTIAL` — project_dir today) is unset, so the
//! suites that predate the gate and drive ticket creation seed it first.
//!
//! The seed goes through the SAME settings door the page uses
//! (`SettingsService::set` — the api_prompts precedent). The `config_changed`
//! audit it emits rides `NO_TICKET_REFERENCE` (ticketless), so the
//! ticket-history + parity assertions (which filter by ticket reference)
//! never see it.

use std::sync::atomic::{AtomicU64, Ordering};

use app::application::settings::SettingsService;
use app::domain::{Actor, SettingKey};

static SCRATCH_SEQ: AtomicU64 = AtomicU64::new(0);

/// Seeds the essential config: `project_dir` pointed at a fresh scratch
/// directory (unique per call — parallel apps stay disjoint). The gate
/// checks the setting is SET; the directory existing keeps the doors that
/// READ it (prompt delivery, the spawn connection header) honest too.
pub async fn seed() {
    let dir = std::env::temp_dir().join(format!(
        "kanbyte-test-essential-{}-{}",
        std::process::id(),
        SCRATCH_SEQ.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::create_dir_all(&dir).expect("the scratch project dir is created");
    SettingsService::new()
        .set(SettingKey::ProjectDir, dir.to_string_lossy().as_ref(), Actor::Auto)
        .await
        .expect("project_dir seeds (the ticket gate's prerequisite)");
}
