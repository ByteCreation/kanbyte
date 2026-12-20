use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::TicketStage;

#[model]
pub struct StagePrompt {
    pub id: i64,
    pub stage: TicketStage,
    /// Version within the stage; edits append a new version (agent-integration R5).
    pub version: i64,
    pub content: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(StagePrompt)]
pub struct StagePromptFactory;

impl StagePromptFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<StagePrompt> {
        create!(StagePrompt {
            stage: TicketStage::Brief,
            version: fake.number(1..=1_000_000),
            content: fake.paragraph(),
        })
    }
}
