use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::SubAgentRole;

#[model]
pub struct SubAgent {
    pub id: i64,
    pub ticket_reference: String,
    pub role: SubAgentRole,
    /// The agent-chosen name component of `<REF> <ROLE-IN-CAPS> <name>`.
    pub name: String,
    /// Not unique: renames change it, and each rename is logged as an event.
    pub session_name: String,
    pub archived_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(SubAgent)]
pub struct SubAgentFactory;

impl SubAgentFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<SubAgent> {
        create!(SubAgent {
            ticket_reference: format!("KB-{}", fake.unique().number(1..=999_999_999)),
            role: SubAgentRole::SpecWriter,
            name: fake.name(),
            session_name: fake.sentence(),
        })
    }
}
