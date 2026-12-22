//! Database models: domain-agnostic laravel-rust row representations.
//!
//! Per design decision 13 these models never import the domain layer; the
//! persistence adapters in `src/infra/sqlite/` map between domain types and
//! these models and implement the domain traits (Phase C architecture).

mod agent;
mod agent_run;
mod agent_token;
mod artifact;
mod artifact_version;
mod dependency;
mod event;
mod setting;
mod stage_prompt;
mod sub_agent;
mod ticket;
mod ticket_edge;
mod todo;
mod user;

pub use agent::{Agent, AgentFactory};
pub use agent_run::{AgentRun, AgentRunFactory, RunStatus, SubAgentRole, ThinkingLevel};
pub use agent_token::{AgentToken, AgentTokenFactory};
pub use artifact::{Artifact, ArtifactFactory};
pub use artifact_version::{ArtifactVersion, ArtifactVersionFactory};
pub use dependency::{Dependency, DependencyFactory, DependencyTargetKind};
pub use event::{Event, EventFactory};
pub use setting::Setting;
pub use stage_prompt::{StagePrompt, StagePromptFactory};
pub use sub_agent::{SubAgent, SubAgentFactory};
pub use ticket::{Ticket, TicketFactory, TicketStage, TicketStatus};
pub use ticket_edge::{EdgeKind, TicketEdge, TicketEdgeFactory};
pub use todo::{Todo, TodoFactory, TodoStatus};
pub use user::{User, UserFactory};
