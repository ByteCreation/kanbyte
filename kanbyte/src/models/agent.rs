use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

/// An agent registry row (add-agent-registry D1/D2): kanbyte's own named-agent
/// configuration — `name` is the unique assignment key, `role` the free label,
/// the optional `model` pin (`providerID/modelID`) the Go-time spawn consumes,
/// and `icon` the optional avatar source (a glyph key or image URL, resolved
/// client-side). `enabled` is the pool flag: disabled entries stay queryable
/// (the settings Agents group renders them) but leave the available-agents
/// pool. No FK to `tickets.assigned_agent` — names may be removed later and
/// assignments degrade to the documented fallback (D3).
#[model]
pub struct Agent {
    pub id: i64,
    /// The unique assignment key (D2) — the registry's identity.
    pub name: String,
    /// Free label (D2): what the agent is for, in the owner's words.
    pub role: String,
    /// Optional `providerID/modelID` pin (D3): the model the ticket's owning
    /// session spawns on when this agent is assigned; unset ⇒ the resolution
    /// chain falls through to the next tier.
    pub model: Option<String>,
    /// Optional avatar source (D6): a glyph key or an image URL, resolved
    /// client-side by name; unknown names keep the documented fallback.
    pub icon: Option<String>,
    /// The pool flag (D2): enabled entries form the available-agents pool
    /// (the board's Assign dropdown + the `agent.default_assigned` pool).
    #[default]
    pub enabled: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(Agent)]
pub struct AgentFactory;

impl AgentFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Agent> {
        create!(Agent {
            name: format!("agent-{}", fake.unique().number(1..=999_999_999)),
            role: fake.word(),
        })
    }
}
