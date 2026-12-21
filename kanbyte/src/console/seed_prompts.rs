use laravel::console::{Console, command};

use crate::application::stage_prompts::StagePromptStore;

/// Seeds version-1 stage prompts for every unseeded stage from the pinned
/// Flow.drawio seeds (agent-integration R5). Idempotent — run it on a fresh
/// install (`cargo run -- kanbyte:seed-prompts`), or rely on the live-spawn
/// core's lazy self-heal; `GET /api/prompts` reads return nothing until one
/// of the two has run (the seeder has no boot hook — review finding).
#[command("kanbyte:seed-prompts")]
async fn seed_prompts(console: &mut Console) -> laravel::Result<()> {
    let seeded = StagePromptStore::new().seed_if_empty().await?;
    console.line(format!("kanbyte:seed-prompts — {seeded} stage prompt(s) seeded"));
    Ok(())
}
