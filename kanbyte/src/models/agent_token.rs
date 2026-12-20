use laravel::db::Json;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

#[model]
pub struct AgentToken {
    pub id: i64,
    pub name: String,
    /// Scoped agent credential (api-parity R4). Schema only in Phase C — per
    /// reviewer N2 no real tokens are seeded or committed here; seeded values
    /// come from env/gitignored config in Phase E.
    pub token: String,
    #[default]
    pub scopes: Json<Vec<String>>,
    pub revoked_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(AgentToken)]
pub struct AgentTokenFactory;

impl AgentTokenFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<AgentToken> {
        create!(AgentToken {
            name: fake.name(),
            // Fake, non-secret placeholder — never a real credential (N2).
            token: fake.alphanumeric(40),
            scopes: vec![],
        })
    }
}
