use laravel::Enum;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

/// Sub-agent role (DB column form; maps to `domain::SubAgentRole`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum SubAgentRole {
    BriefReviewer,
    SpecWriter,
    SpecReviewer,
    TaskBuilder,
    TaskReviewer,
    TaskExecutor,
    TaskExecutorReviewer,
    ReviewerBuilder,
    ReviewerReviewer,
    TestBuilder,
    TestReviewer,
}

/// Run lifecycle status (DB column form; maps to `domain::RunStatus`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "lowercase")]
pub enum RunStatus {
    Active,
    Paused,
    Stalled,
    Completed,
}

/// Thinking level (DB column form; maps to `domain::ThinkingLevel`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "lowercase")]
pub enum ThinkingLevel {
    Default,
    High,
}

#[model]
pub struct AgentRun {
    pub id: i64,
    /// The ticket this run executes; owning-agent pairing is discoverable
    /// through this reference plus the ticket's event history.
    pub ticket_reference: String,
    /// `None` for the owning KanByte agent's run; `Some(role)` for a roster
    /// sub-agent run.
    pub role: Option<SubAgentRole>,
    pub session_name: String,
    /// The OpenCode session id this run drives (opaque `ses_…` string).
    /// Stall-recovery nudges and message injection target it (agent-integration
    /// R7/R8). `None` for runs accepted before the D-part-3b column existed.
    pub opencode_session_id: Option<String>,
    #[default]
    pub status: RunStatus,
    pub error: Option<String>,
    /// The thinking level actually run.
    #[default]
    pub thinking: ThinkingLevel,
    /// The requested level when a fallback was recorded (agent-integration R2);
    /// a fallback exists iff this is set and `thinking` is the level run.
    pub fallback_requested: Option<ThinkingLevel>,
    #[default]
    pub signoff_iterations: i64,
    #[default]
    pub heartbeat_count: i64,
    /// Wall-clock liveness for the Phase D5 supervisor sweep.
    pub last_heartbeat_at: Option<Timestamp>,
    pub herdr_tab_id: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(AgentRun)]
pub struct AgentRunFactory;

impl AgentRunFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<AgentRun> {
        create!(AgentRun {
            ticket_reference: format!("KB-{}", fake.unique().number(1..=999_999_999)),
            role: None,
            session_name: fake.sentence(),
            thinking: ThinkingLevel::Default,
        })
    }
}
