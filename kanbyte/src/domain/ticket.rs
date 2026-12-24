//! Ticket aggregate: identity, lifecycle status, tags, and stage placement.
//!
//! Pure domain: no framework, database, or HTTP types (design decision 13).
//! Spec sources: ticket-lifecycle (single-ticket lifecycle); the one ticket
//! keeps its reference across every stage it advances through in place.

/// Pipeline stage a ticket belongs to (GLOSSARY "Stage"). A ticket advances
/// its stage IN PLACE (Brief→Spec→Tasks→Review→Test→Done) on its one
/// reference — the board column moves with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stage {
    Brief,
    Spec,
    Tasks,
    Review,
    Test,
    Done,
}

impl Stage {
    /// The stage vocabulary the session naming uses: the stage in title case —
    /// the board-column vocabulary (GLOSSARY "Ticket type").
    pub fn ticket_type(self) -> &'static str {
        match self {
            Stage::Brief => "Brief",
            Stage::Spec => "Spec",
            Stage::Tasks => "Tasks",
            Stage::Review => "Review",
            Stage::Test => "Test",
            Stage::Done => "Done",
        }
    }
}

/// Ticket lifecycle status (single-ticket lifecycle). The `closed` status is
/// retired: a ticket advances its stage in place and is never closed by a
/// successor. `Inactive` is the soft-deleted state (orthogonal to the stage
/// walk): deletion is status-only and a ticket is never hard-deleted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TicketStatus {
    Pending,
    GreenLit,
    InProgress,
    Done,
    Inactive,
}

pub trait Ticket {
    /// Database primary key, surfaced so a Done card can show it for direct
    /// database lookup (ticket-lifecycle R6).
    fn db_id(&self) -> i64;

    /// Stable human-readable reference (`<REF>`), unique across all tickets and
    /// preserved across every stage of the ticket's lifecycle — the one
    /// reference never changes (single-ticket lifecycle). Uniqueness
    /// enforcement lives in the persistence layer (phase C); the trait contract
    /// is that the reference identifies exactly one ticket.
    fn reference(&self) -> &str;

    fn stage(&self) -> Stage;

    fn status(&self) -> TicketStatus;

    fn set_status(&mut self, status: TicketStatus);

    /// Agent-generated tags displayed on the card meta line (ticket-lifecycle R3).
    fn tags(&self) -> &[String];

    fn is_inactive(&self) -> bool {
        self.status() == TicketStatus::Inactive
    }

    fn is_active(&self) -> bool {
        !self.is_inactive()
    }

    /// Done is terminal: no further action is accepted on the ticket, but all
    /// of its data remains queryable (ticket-lifecycle "Done is terminal and
    /// preserved"). Done is the final stage of the one ticket — there is no
    /// separate "Done ticket".
    fn is_terminal(&self) -> bool {
        self.status() == TicketStatus::Done
    }

    /// Soft delete: sets status to `Inactive` only; never removes the ticket
    /// (ticket-lifecycle R4). Confirmation and event logging are service concerns.
    fn soft_delete(&mut self) {
        self.set_status(TicketStatus::Inactive);
    }

    /// Restore an inactive ticket back to active (ticket-lifecycle R4). The
    /// spec only requires "returns to active"; `Pending` is the lifecycle's
    /// re-entry state, so that is the default. A service may instead restore
    /// to any specific status via `set_status` (e.g. the pre-delete status).
    fn restore(&mut self) {
        self.set_status(TicketStatus::Pending);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    struct InMemoryTicket {
        db_id: i64,
        reference: String,
        stage: Stage,
        status: TicketStatus,
        tags: Vec<String>,
    }

    impl Ticket for InMemoryTicket {
        fn db_id(&self) -> i64 {
            self.db_id
        }
        fn reference(&self) -> &str {
            &self.reference
        }
        fn stage(&self) -> Stage {
            self.stage
        }
        fn status(&self) -> TicketStatus {
            self.status
        }
        fn set_status(&mut self, status: TicketStatus) {
            self.status = status;
        }
        fn tags(&self) -> &[String] {
            &self.tags
        }
    }

    /// Test double for reference minting: demonstrates the unique-reference
    /// contract (DB-enforced in phase C, task 3.2).
    struct TicketRegistry {
        next_db_id: i64,
        references: Vec<String>,
    }

    impl TicketRegistry {
        fn new() -> Self {
            Self {
                next_db_id: 1,
                references: Vec::new(),
            }
        }

        fn mint(&mut self, reference: &str, stage: Stage, tags: Vec<String>) -> Result<InMemoryTicket, String> {
            if self.references.iter().any(|existing| existing == reference) {
                return Err(format!("duplicate reference {reference}"));
            }
            self.references.push(reference.to_string());
            let ticket = InMemoryTicket {
                db_id: self.next_db_id,
                reference: reference.to_string(),
                stage,
                status: TicketStatus::Pending,
                tags,
            };
            self.next_db_id += 1;
            Ok(ticket)
        }
    }

    #[test]
    fn references_are_unique_and_stable() {
        let mut registry = TicketRegistry::new();
        let mut brief = registry.mint("KB-1", Stage::Brief, vec!["auth".to_string()]).unwrap();
        let tasks = registry.mint("KB-2", Stage::Tasks, Vec::new()).unwrap();

        assert_eq!(
            registry.mint("KB-1", Stage::Brief, Vec::new()).unwrap_err(),
            "duplicate reference KB-1"
        );

        brief.set_status(TicketStatus::GreenLit);
        brief.soft_delete();
        assert_eq!(brief.reference(), "KB-1");
        assert_eq!(tasks.reference(), "KB-2");
        assert_ne!(brief.db_id(), tasks.db_id());
    }

    #[test]
    fn status_lifecycle_covers_every_state() {
        let mut ticket = InMemoryTicket {
            db_id: 1,
            reference: "KB-1".to_string(),
            stage: Stage::Brief,
            status: TicketStatus::Pending,
            tags: Vec::new(),
        };

        assert_eq!(ticket.status(), TicketStatus::Pending);
        ticket.set_status(TicketStatus::GreenLit);
        ticket.set_status(TicketStatus::InProgress);
        ticket.set_status(TicketStatus::Done);
        assert_eq!(ticket.status(), TicketStatus::Done);
        assert!(ticket.is_terminal());
    }

    #[test]
    fn soft_delete_is_status_only_and_preserves_all_data() {
        let mut ticket = InMemoryTicket {
            db_id: 7,
            reference: "KB-7".to_string(),
            stage: Stage::Spec,
            status: TicketStatus::InProgress,
            tags: vec!["api".to_string(), "ui".to_string()],
        };

        ticket.soft_delete();

        assert!(ticket.is_inactive());
        assert!(!ticket.is_active());
        assert_eq!(ticket.status(), TicketStatus::Inactive);
        assert_eq!(ticket.db_id(), 7);
        assert_eq!(ticket.reference(), "KB-7");
        assert_eq!(ticket.stage(), Stage::Spec);
        assert_eq!(ticket.tags(), ["api", "ui"]);
    }

    #[test]
    fn restore_returns_an_inactive_ticket_to_active() {
        let mut ticket = InMemoryTicket {
            db_id: 1,
            reference: "KB-1".to_string(),
            stage: Stage::Brief,
            status: TicketStatus::Pending,
            tags: Vec::new(),
        };

        ticket.soft_delete();
        assert!(ticket.is_inactive());

        ticket.restore();
        assert!(ticket.is_active());
        assert_eq!(ticket.status(), TicketStatus::Pending);
    }

    #[test]
    fn done_is_terminal_but_remains_fully_queryable() {
        let mut ticket = InMemoryTicket {
            db_id: 42,
            reference: "KB-42".to_string(),
            stage: Stage::Done,
            status: TicketStatus::Done,
            tags: vec!["done".to_string()],
        };

        assert!(ticket.is_terminal());
        assert!(ticket.is_active());
        assert_eq!(ticket.db_id(), 42);
        assert_eq!(ticket.reference(), "KB-42");

        ticket.set_status(TicketStatus::Inactive);
        assert!(!ticket.is_terminal());
    }

    #[test]
    fn tags_and_stage_are_exposed() {
        let ticket = InMemoryTicket {
            db_id: 3,
            reference: "KB-3".to_string(),
            stage: Stage::Test,
            status: TicketStatus::Pending,
            tags: vec!["tests".to_string(), "ui".to_string()],
        };

        assert_eq!(ticket.stage(), Stage::Test);
        assert_eq!(ticket.tags(), ["tests", "ui"]);
    }

    #[test]
    fn the_ticket_type_is_the_stage_in_title_case() {
        // The session-naming vocabulary (GLOSSARY "Ticket type"): every stage
        // renders as its board-column label, verbatim.
        assert_eq!(Stage::Brief.ticket_type(), "Brief");
        assert_eq!(Stage::Spec.ticket_type(), "Spec");
        assert_eq!(Stage::Tasks.ticket_type(), "Tasks");
        assert_eq!(Stage::Review.ticket_type(), "Review");
        assert_eq!(Stage::Test.ticket_type(), "Test");
        assert_eq!(Stage::Done.ticket_type(), "Done");
    }
}
