use laravel::Enum;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

/// Chain edge kind (DB column form; maps to `domain::EdgeKind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum EdgeKind {
    Origin,
    Generated,
    ClosedBy,
}

#[model]
pub struct TicketEdge {
    pub id: i64,
    pub kind: EdgeKind,
    /// Edge endpoints are ticket references — stable human-readable ids that
    /// persist across the chain (design decision 6).
    pub from_reference: String,
    pub to_reference: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(TicketEdge)]
pub struct TicketEdgeFactory;

impl TicketEdgeFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<TicketEdge> {
        create!(TicketEdge {
            kind: EdgeKind::Generated,
            from_reference: format!("KB-{}", fake.unique().number(1..=999_999_999)),
            to_reference: format!("KB-{}", fake.unique().number(1..=999_999_999)),
        })
    }
}
