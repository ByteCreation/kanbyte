//! Application layer: domain services (design decision 13).
//!
//! Services orchestrate the domain traits defined in `crate::domain`,
//! keeping business logic independent of the framework and of infra adapters.
//!
//! Phase D-part-1 services:
//!
//! - [`event_log`] — the event hub (task 4.1): every state mutation emits
//!   through it, and no service writes events any other way.
//! - [`artifacts`] — append-only artifact versioning (task 4.3).
//! - [`dependencies`] — fail-closed dependency gating resolver (task 4.4).
//! - [`stage_prompts`] — project-committed stage prompt files with the
//!   embedded stock fallback (add-stage-prompt-files).
//!
//! Phase D-part-2 service:
//!
//! - [`pipeline`] — the pipeline engine (task 4.2): chain generation/closure,
//!   the green-light gate, rework cycles with finding lineage, ungated
//!   auto-advance, the in-progress marking rule, the Done terminal, and
//!   restart via Brief — every entry point taking an actor channel.
//!
//! Phase D-part-3a service:
//!
//! - [`agent_integration`] — the agent integration service (task 4.5, R1–R4):
//!   owning-agent acceptance rename, roster spawn with the thinking policy and
//!   recorded fallback, per-stage roster naming, sign-off iteration logging,
//!   and previous-stage sub-agent archival with herdr tab closure — every event
//!   through the hub. R6–R8 are the agent supervision service below.
//!
//! Phase D-part-3b service:
//!
//! - [`agent_supervisor`] — the agent supervision service (task 4.5, R6–R8):
//!   the heartbeat writer, the minute-granularity supervisor sweep (silent
//!   runs → stalled, surfaced on the card; NO backfill of missed minutes),
//!   automatic stall recovery (nudge → regenerate carrying ticket history;
//!   never on gated stops), pause/resume, and message injection — every event
//!   through the hub.
//!
//! Phase E-1a glue services (FLAG E1a — additive; each documented at its
//! module): the HTTP endpoint surface the Phase D services left to the
//! callers.
//!
//! - [`tickets`] — the ticket-resource surface (list/get/update/confirmed
//!   soft delete/restore/board/review-prompt channel).
//! - [`todos`] — the todo surface (list/status/pause/resume/send-message;
//!   record-only todos refuse every action).
//! - [`tokens`] — scoped-token issuance/revocation/listing + the scope model
//!   the auth middleware checks (task 5.3; api-parity R4).
//! - [`delivery`] — best-effort live message delivery to the owning agent's
//!   OpenCode session (Phase E-1b glue; fail-soft — the event log remains the
//!   parity source of truth).
//!
//! Live stage-execution spawn (add-live-agent-spawn):
//!
//! - [`live_spawn`] — the Go trigger's production spawn: the L2 sequence
//!   (archive → create → accept → roster → prompt behind the connection
//!   header) behind the `KANBYTE_LIVE_SPAWN` flag, idempotent on existing
//!   runs, fail-soft with the `AgentSpawnFailed` audit event.
//!
//! Settings (add-settings-page):
//!
//! - [`settings`] — the settings service: the db → env → default resolution
//!   (read per use, D1/D4), per-key validation dispatch, secret refusal (D5),
//!   and the `config_changed` audit emission (D9). The page and the parity
//!   API both resolve and write through it; every consumer reads settings
//!   through it (task 3.3).
//!
//! Session recovery (add-session-recovery D2–D4, D8):
//!
//! - [`session_recovery`] — the two parity endpoints' service layer:
//!   reconnect (restore the binding of a still-available session — no
//!   recreation, no prompt) and restart (a fresh session on the chosen model
//!   or the pin chain, re-paired as a new run record carrying the ticket
//!   history — the supervisor's regeneration pattern, both doors).
//!
//! The domain `EventLog` trait deliberately has NO DB-backed impl: the trait is
//! sync (`fn append(&mut self, …) -> Event`) while the repositories are async,
//! and blocking on async DB work inside a sync trait method is unsound on an
//! async runtime. [`event_log::EventLogService`] is the DB-backed hub the other
//! services emit through; the trait stays the pure contract for in-memory
//! doubles (its Phase B tests are the contract), and the domain's public
//! `Event::record` constructor (FLAG B) keeps a future DB-backed trait impl
//! possible should one ever be needed.

pub mod agent_integration;
pub mod agent_registry;
pub mod agent_supervisor;
pub mod artifacts;
pub mod delivery;
pub mod dependencies;
pub mod event_log;
pub mod live_spawn;
pub mod pipeline;
pub mod session_recovery;
pub mod settings;
pub mod stage_prompts;
pub mod tickets;
pub mod todos;
pub mod tokens;
