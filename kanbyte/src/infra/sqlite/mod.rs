//! SQLite persistence adapter: implements the domain traits for storage.
//!
//! Architecture (design decision 13): the dependency direction is strictly
//! domain ← infra. `src/models/` holds domain-agnostic `#[model]` structs with
//! DB-mapped column types (no `crate::domain` imports — the domain enums carry
//! no serde/Enum derives and must stay pure), and this module owns every
//! domain-trait implementation plus the enum mapping between the two worlds
//! ([`mapping`]).
//!
//! Each aggregate is exposed as two things:
//!
//! - a **view** struct (e.g. [`tickets::TicketView`]) — a plain in-memory
//!   struct implementing the domain trait, so the domain's sync trait methods
//!   (`set_status`, `append_version`, …) work without awaiting the DB;
//! - a **repository** (e.g. [`tickets::TicketRepository`]) — async methods
//!   that load/save model rows and return fresh views. Mutators that change
//!   state go through the repository so the write is persisted; the view's
//!   trait mutators cover the in-memory contract.
//!
//! Domain type names (`Ticket`, `AgentRun`, `Event`, `Todo`, …) clash with
//! model struct names, so trait impls use fully-qualified paths
//! (`impl domain::Ticket for TicketView`) and model imports are aliased.
//!
//! No hard-delete path exists anywhere in this layer: soft delete is a status
//! transition (`tickets.rs`), the event log is append-only (`events.rs`), and
//! artifact versions are append-only (`artifacts.rs`). The `delete` methods
//! the `#[model]` macro generates are never called by any repository.

pub mod agent_registry;
pub mod agent_tokens;
pub mod artifacts;
pub mod chain;
pub mod dependencies;
pub mod events;
pub mod mapping;
pub mod runs;
pub mod settings;
pub mod stage_prompts;
pub mod sub_agents;
pub mod tickets;
pub mod todos;
