use laravel::Enum;
use laravel::db::Json;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

/// Pipeline stage a ticket belongs to (DB column form; maps to `domain::Stage`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "lowercase")]
pub enum TicketStage {
    Brief,
    Spec,
    Tasks,
    Review,
    Test,
    Done,
}

/// Ticket lifecycle status (DB column form; maps to `domain::TicketStatus`).
/// The `closed` status is retired (single-ticket lifecycle — a ticket advances
/// stage in place, never closed by a successor). `Inactive` is the
/// soft-deleted state — tickets are never hard-deleted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "kebab-case")]
pub enum TicketStatus {
    Pending,
    GreenLit,
    InProgress,
    Done,
    Inactive,
}

#[model]
pub struct Ticket {
    pub id: i64,
    /// Stable human-readable reference (`<REF>`), unique across all tickets.
    pub reference: String,
    pub title: String,
    pub description: String,
    pub stage: TicketStage,
    #[default]
    pub status: TicketStatus,
    #[default]
    pub tags: Json<Vec<String>>,
    /// The ticket's assigned agent (add-agent-registry D3): a registry name,
    /// optional — an unassigned ticket resolves its spawn pin through
    /// `agent.default_assigned` → the global `opencode_model` → the server
    /// default. No FK: a removed registry name degrades to the documented
    /// fallback. Set through `POST /api/tickets/{reference}/assign-agent`.
    pub assigned_agent: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(Ticket)]
pub struct TicketFactory;

impl TicketFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Ticket> {
        create!(Ticket {
            reference: format!("KB-{}", fake.unique().number(1..=999_999_999)),
            title: fake.sentence(),
            description: fake.paragraph(),
            stage: TicketStage::Brief,
            tags: vec![],
        })
    }
}
