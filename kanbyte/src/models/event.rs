use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

#[model]
pub struct Event {
    pub id: i64,
    /// Global append order assigned by the log on append; unique.
    pub seq: i64,
    pub ticket_reference: String,
    /// Event variant identifier; `stage` is populated only for `stage_triggered`.
    pub kind: String,
    pub stage: Option<String>,
    /// Actor channel: human-UI / Overseer-Agent / KanByte agent / auto.
    pub actor: String,
    pub detail: String,
    pub occurred_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(Event)]
pub struct EventFactory;

impl EventFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Event> {
        create!(Event {
            seq: fake.number(1..=999_999_999),
            ticket_reference: format!("KB-{}", fake.unique().number(1..=999_999_999)),
            kind: "ticket_created",
            stage: None,
            actor: "auto",
            detail: fake.sentence(),
            occurred_at: laravel::now(),
        })
    }
}
