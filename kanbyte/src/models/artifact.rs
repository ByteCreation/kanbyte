use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::TicketStage;

#[model]
pub struct Artifact {
    pub id: i64,
    /// The stage ticket this artifact belongs to; unique — each ticket owns
    /// exactly one artifact (artifacts-and-todos R1).
    pub ticket_reference: String,
    pub stage: TicketStage,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(Artifact)]
pub struct ArtifactFactory;

impl ArtifactFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Artifact> {
        create!(Artifact {
            ticket_reference: format!("KB-{}", fake.unique().number(1..=999_999_999)),
            stage: TicketStage::Brief,
        })
    }
}
