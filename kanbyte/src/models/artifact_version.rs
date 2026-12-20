use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

#[model]
pub struct ArtifactVersion {
    pub id: i64,
    pub artifact_id: i64,
    /// Strictly increasing per artifact; append-only, never overwritten
    /// (artifacts-and-todos R1).
    pub version: i64,
    pub content: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(ArtifactVersion)]
pub struct ArtifactVersionFactory;

impl ArtifactVersionFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<ArtifactVersion> {
        create!(ArtifactVersion {
            artifact_id: fake.number(1..=1_000_000),
            version: fake.number(1..=1_000_000),
            content: fake.paragraph(),
        })
    }
}
