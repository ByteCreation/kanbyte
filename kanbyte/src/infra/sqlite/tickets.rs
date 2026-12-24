//! Ticket persistence: [`TicketView`] implements `domain::Ticket` over rows in
//! the `tickets` table; [`TicketRepository`] is the async write/read path.
//!
//! Soft delete (ticket-lifecycle R4) is status-only — the row is never removed
//! — and both `soft_delete` and `restore` record their event
//! ([`domain::EventKind::TicketSoftDeleted`] /
//! [`domain::EventKind::TicketRestored`]) in the same transaction.

use laravel::db;
use laravel::model::{create, update};

use crate::domain::{self, Actor};
use crate::infra::sqlite::events::EventRepository;
use crate::infra::sqlite::mapping;
use crate::models::{Ticket as TicketModel, TicketStatus as DbTicketStatus};

/// In-memory view of a ticket row; implements `domain::Ticket`.
///
/// Carries `title`/`description` beyond the trait surface: the Done card (F2)
/// shows them, and Phase D reads them through the same view.
#[derive(Clone, Debug)]
pub struct TicketView {
    pub db_id: i64,
    pub reference: String,
    pub title: String,
    pub description: String,
    pub stage: domain::Stage,
    pub status: domain::TicketStatus,
    pub tags: Vec<String>,
    /// The ticket's assigned agent (add-agent-registry D3): a registry name,
    /// `None` when unassigned. No FK — a removed registry name degrades to the
    /// documented fallback.
    pub assigned_agent: Option<String>,
}

impl domain::Ticket for TicketView {
    fn db_id(&self) -> i64 {
        self.db_id
    }

    fn reference(&self) -> &str {
        &self.reference
    }

    fn stage(&self) -> domain::Stage {
        self.stage
    }

    fn status(&self) -> domain::TicketStatus {
        self.status
    }

    fn set_status(&mut self, status: domain::TicketStatus) {
        self.status = status;
    }

    fn tags(&self) -> &[String] {
        &self.tags
    }
}

fn from_model(row: &TicketModel) -> TicketView {
    TicketView {
        db_id: row.id,
        reference: row.reference.clone(),
        title: row.title.clone(),
        description: row.description.clone(),
        stage: mapping::stage_from_db(row.stage),
        status: mapping::status_from_db(row.status),
        tags: row.tags.0.clone(),
        assigned_agent: row.assigned_agent.clone(),
    }
}

/// Input for [`TicketRepository::create`]. The reference is minted by the
/// repository, never supplied by the caller.
#[derive(Clone, Debug)]
pub struct NewTicket {
    pub title: String,
    pub description: String,
    pub stage: domain::Stage,
    pub tags: Vec<String>,
}

/// Input for [`TicketRepository::update_content`]: only `Some` fields are
/// written (the `None` fields keep their stored values).
#[derive(Clone, Debug, Default)]
pub struct TicketContentUpdate {
    pub title: Option<String>,
    pub description: Option<String>,
    pub tags: Option<Vec<String>>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct TicketRepository;

impl TicketRepository {
    /// Creates a ticket, minting its stable `KB-{n}` reference inside a
    /// transaction (`n` = max id + 1). Tickets are never hard-deleted, so a
    /// minted reference is never re-used; the unique index on
    /// `tickets.reference` is the backstop (design decision 6).
    pub async fn create(&self, input: NewTicket) -> laravel::Result<TicketView> {
        db::transaction(async |_| {
            let next = TicketModel::query().max(TicketModel::id).await?.unwrap_or(0) + 1;
            let row = create!(TicketModel {
                reference: format!("KB-{next}"),
                title: input.title.clone(),
                description: input.description.clone(),
                stage: mapping::stage_to_db(input.stage),
                tags: input.tags.clone(),
            })
            .await?;
            Ok(from_model(&row))
        })
        .await
    }

    pub async fn find(&self, db_id: i64) -> laravel::Result<Option<TicketView>> {
        Ok(TicketModel::find(db_id).await?.as_ref().map(from_model))
    }

    pub async fn find_by_reference(&self, reference: &str) -> laravel::Result<Option<TicketView>> {
        let row = TicketModel::query()
            .filter(TicketModel::reference.eq(reference))
            .first()
            .await?;
        Ok(row.as_ref().map(from_model))
    }

    pub async fn all(&self) -> laravel::Result<Vec<TicketView>> {
        let rows = TicketModel::query().order_by(TicketModel::id).get().await?;
        Ok(rows.iter().map(from_model).collect())
    }

    /// Persists a status transition. Idempotency guards and event logging for
    /// lifecycle transitions are service concerns (Phase D); this method is
    /// the plain persistence path.
    pub async fn set_status(&self, reference: &str, status: domain::TicketStatus) -> laravel::Result<TicketView> {
        let mut row = TicketModel::query()
            .filter(TicketModel::reference.eq(reference))
            .first_or_fail()
            .await?;
        update!(row {
            status: mapping::status_to_db(status)
        })
        .await?;
        Ok(from_model(&row))
    }

    /// Persists a stage transition — the single-ticket lifecycle's in-place
    /// stage advancement (the board column moves with it; the reference never
    /// changes). Plain persistence: the stage-position guards and event logging
    /// are the engine's concern (as with `set_status`).
    pub async fn set_stage(&self, reference: &str, stage: domain::Stage) -> laravel::Result<TicketView> {
        let mut row = TicketModel::query()
            .filter(TicketModel::reference.eq(reference))
            .first_or_fail()
            .await?;
        update!(row {
            stage: mapping::stage_to_db(stage)
        })
        .await?;
        Ok(from_model(&row))
    }

    /// Content update (title/description/tags) — the additive path the Phase
    /// E ticket `update` endpoint needs (FLAG E1a: one additive method on the
    /// Phase C repository; no existing behavior changes). Only `Some` fields
    /// are written; the idempotency and terminal/inactive guards are the
    /// application service's concern (as with `set_status`).
    pub async fn update_content(&self, reference: &str, content: &TicketContentUpdate) -> laravel::Result<TicketView> {
        let mut row = TicketModel::query()
            .filter(TicketModel::reference.eq(reference))
            .first_or_fail()
            .await?;
        let title = content.title.clone().unwrap_or_else(|| row.title.clone());
        let description = content.description.clone().unwrap_or_else(|| row.description.clone());
        let tags = content
            .tags
            .clone()
            .map(laravel::db::Json)
            .unwrap_or_else(|| row.tags.clone());
        update!(row {
            title,
            description,
            tags
        })
        .await?;
        Ok(from_model(&row))
    }

    /// The agent-assignment write path (add-agent-registry D3): sets the
    /// ticket's `assigned_agent` (`None` unassigns). Plain persistence — the
    /// registry-existence / Done / inactive guards and the `agent_assigned`
    /// event are the application service's concern (as with `update_content`).
    pub async fn set_assigned_agent(&self, reference: &str, agent: Option<String>) -> laravel::Result<TicketView> {
        let mut row = TicketModel::query()
            .filter(TicketModel::reference.eq(reference))
            .first_or_fail()
            .await?;
        update!(row { assigned_agent: agent }).await?;
        Ok(from_model(&row))
    }

    /// Soft delete (ticket-lifecycle R4): status becomes `Inactive` in the
    /// same transaction as the event row; the ticket row itself is never
    /// removed and stays fully queryable.
    pub async fn soft_delete(&self, reference: &str, actor: Actor) -> laravel::Result<TicketView> {
        db::transaction(async |_| {
            let mut row = TicketModel::query()
                .filter(TicketModel::reference.eq(reference))
                .first_or_fail()
                .await?;
            update!(row {
                status: DbTicketStatus::Inactive
            })
            .await?;
            EventRepository
                .record(
                    reference,
                    domain::EventKind::TicketSoftDeleted,
                    actor,
                    format!("ticket {reference} soft-deleted"),
                )
                .await?;
            Ok(from_model(&row))
        })
        .await
    }

    /// Restore (ticket-lifecycle R4): an inactive ticket returns to active —
    /// `Pending` is the lifecycle's re-entry state (the domain default) —
    /// recorded as an event in the same transaction.
    pub async fn restore(&self, reference: &str, actor: Actor) -> laravel::Result<TicketView> {
        db::transaction(async |_| {
            let mut row = TicketModel::query()
                .filter(TicketModel::reference.eq(reference))
                .first_or_fail()
                .await?;
            update!(row {
                status: DbTicketStatus::Pending
            })
            .await?;
            EventRepository
                .record(
                    reference,
                    domain::EventKind::TicketRestored,
                    actor,
                    format!("ticket {reference} restored"),
                )
                .await?;
            Ok(from_model(&row))
        })
        .await
    }
}
