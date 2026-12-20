//! Ticket chain persistence: [`ChainGraph`] implements `domain::TicketChain`
//! over rows in the `ticket_edges` table; [`ChainRepository`] is the async
//! write/read path.
//!
//! Edges key on ticket reference strings (design decision 6) rather than row
//! ids: references are stable across the chain and survive any ticket
//! re-numbering. The unique index on `(kind, from_reference, to_reference)`
//! makes link idempotent at the DB level.

use laravel::model::create;

use crate::domain::{self, ChainEdge};
use crate::infra::sqlite::mapping;
use crate::models::TicketEdge;

/// In-memory graph of chain edges; implements `domain::TicketChain` so the
/// domain's cycle-safe traversal applies to persisted chains.
#[derive(Clone, Debug, Default)]
pub struct ChainGraph {
    pub edges: Vec<ChainEdge>,
}

impl domain::TicketChain for ChainGraph {
    fn link(&mut self, kind: domain::EdgeKind, from: &str, to: &str) {
        self.edges.push(ChainEdge {
            kind,
            from: from.to_string(),
            to: to.to_string(),
        });
    }

    fn edges(&self) -> &[ChainEdge] {
        &self.edges
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ChainRepository;

impl ChainRepository {
    /// Records a chain edge. Idempotent: re-linking an existing
    /// `(kind, from, to)` triple is a no-op that returns the stored edge, so
    /// callers don't need to check first (the unique index is the backstop).
    pub async fn link(&self, kind: domain::EdgeKind, from: &str, to: &str) -> laravel::Result<ChainEdge> {
        let db_kind = mapping::edge_kind_to_db(kind);
        let existing = TicketEdge::query()
            .filter(TicketEdge::kind.eq(db_kind))
            .filter(TicketEdge::from_reference.eq(from))
            .filter(TicketEdge::to_reference.eq(to))
            .first()
            .await?;
        if existing.is_none() {
            create!(TicketEdge {
                kind: db_kind,
                from_reference: from.to_string(),
                to_reference: to.to_string(),
            })
            .await?;
        }
        Ok(ChainEdge {
            kind,
            from: from.to_string(),
            to: to.to_string(),
        })
    }

    /// The full chain graph in row order, for trait-based traversal
    /// (`origin`, `generated`, `closed_by`, `predecessors`, `traverse`).
    pub async fn graph(&self) -> laravel::Result<ChainGraph> {
        let rows = TicketEdge::query().order_by(TicketEdge::id).get().await?;
        Ok(ChainGraph {
            edges: rows
                .iter()
                .map(|row| ChainEdge {
                    kind: mapping::edge_kind_from_db(row.kind),
                    from: row.from_reference.clone(),
                    to: row.to_reference.clone(),
                })
                .collect(),
        })
    }

    /// Edges touching `reference` at either endpoint — the lineage summary a
    /// ticket detail view shows.
    pub async fn edges_for(&self, reference: &str) -> laravel::Result<Vec<ChainEdge>> {
        let rows = TicketEdge::query()
            .filter(TicketEdge::from_reference.eq(reference) | TicketEdge::to_reference.eq(reference))
            .order_by(TicketEdge::id)
            .get()
            .await?;
        Ok(rows
            .iter()
            .map(|row| ChainEdge {
                kind: mapping::edge_kind_from_db(row.kind),
                from: row.from_reference.clone(),
                to: row.to_reference.clone(),
            })
            .collect())
    }
}
