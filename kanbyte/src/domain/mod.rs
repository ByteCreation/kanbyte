//! Domain layer: trait-first module boundaries (design decision 13).
//!
//! Domain traits are defined here (Phase B, tasks §2) before any business
//! logic; application services depend on these traits, and infra adapters only
//! implement them — the dependency direction never inverts. Nothing in this
//! module imports from application/api/ui/infra, and no framework, database,
//! or HTTP types appear in trait signatures.
//!
//! Each trait ships with in-module contract tests against in-memory test
//! doubles; those tests are the contract later implementations must satisfy.

pub mod agent;
pub mod agent_registry;
pub mod artifact;
pub mod dependency;
pub mod event_log;
pub mod herdr;
pub mod opencode;
pub mod settings;
pub mod ticket;
pub mod ticket_chain;
pub mod todo;

pub use agent::{
    AgentRun, Roster, RosterKey, RunStatus, StandardRoster, SubAgentRole, ThinkingDecision, ThinkingFallback,
    ThinkingLevel, owning_session_name,
};
pub use agent_registry::{AgentRegistryEntry, AgentRepository, AgentRepositoryError};
pub use artifact::{Artifact, ArtifactVersion};
pub use dependency::{Dependency, DependencyStatuses, DependencyTarget};
pub use event_log::{Actor, Event, EventKind, EventLog, NewEvent};
pub use herdr::{Herdr, HerdrTabId, HerdrWorkspaceId, TabLiveness};
pub use opencode::{SessionDriver, SessionDriverError, SessionId};
pub use settings::{
    ResolvedSetting, SettingKey, SettingOverride, SettingSource, SettingValueType, SettingsRepository,
    SettingsStoreError,
};
pub use ticket::{Stage, Ticket, TicketStatus};
pub use ticket_chain::{ChainEdge, EdgeKind, TicketChain};
pub use todo::{Todo, TodoId, TodoStatus};
