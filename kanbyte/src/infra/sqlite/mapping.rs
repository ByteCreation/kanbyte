//! Domain ↔ model enum mapping.
//!
//! The domain enums are pure (no `serde`/`Enum` derives — design decision 13),
//! while laravel-rust model columns require DB-mappable enums. Every enum pair
//! is mapped here with exhaustive (compile-checked) matches so a new variant on
//! either side fails to compile rather than silently mis-storing.

use crate::domain;
use crate::models;

/// Canonical stored kind strings for the ticket soft-delete / restore events
/// (ticket-lifecycle R4). These were provisional strings in phase C (FLAG A);
/// `domain::EventKind` now carries [`domain::EventKind::TicketSoftDeleted`] and
/// [`domain::EventKind::TicketRestored`], and the mapping functions below treat
/// these exact strings as the canonical stored form.
pub const TICKET_SOFT_DELETED: &str = "ticket_soft_deleted";
pub const TICKET_RESTORED: &str = "ticket_restored";

pub fn stage_to_db(stage: domain::Stage) -> models::TicketStage {
    match stage {
        domain::Stage::Brief => models::TicketStage::Brief,
        domain::Stage::Spec => models::TicketStage::Spec,
        domain::Stage::Tasks => models::TicketStage::Tasks,
        domain::Stage::Review => models::TicketStage::Review,
        domain::Stage::Test => models::TicketStage::Test,
        domain::Stage::Done => models::TicketStage::Done,
    }
}

pub fn stage_from_db(stage: models::TicketStage) -> domain::Stage {
    match stage {
        models::TicketStage::Brief => domain::Stage::Brief,
        models::TicketStage::Spec => domain::Stage::Spec,
        models::TicketStage::Tasks => domain::Stage::Tasks,
        models::TicketStage::Review => domain::Stage::Review,
        models::TicketStage::Test => domain::Stage::Test,
        models::TicketStage::Done => domain::Stage::Done,
    }
}

pub fn status_to_db(status: domain::TicketStatus) -> models::TicketStatus {
    match status {
        domain::TicketStatus::Pending => models::TicketStatus::Pending,
        domain::TicketStatus::GreenLit => models::TicketStatus::GreenLit,
        domain::TicketStatus::InProgress => models::TicketStatus::InProgress,
        domain::TicketStatus::Closed => models::TicketStatus::Closed,
        domain::TicketStatus::Done => models::TicketStatus::Done,
        domain::TicketStatus::Inactive => models::TicketStatus::Inactive,
    }
}

pub fn status_from_db(status: models::TicketStatus) -> domain::TicketStatus {
    match status {
        models::TicketStatus::Pending => domain::TicketStatus::Pending,
        models::TicketStatus::GreenLit => domain::TicketStatus::GreenLit,
        models::TicketStatus::InProgress => domain::TicketStatus::InProgress,
        models::TicketStatus::Closed => domain::TicketStatus::Closed,
        models::TicketStatus::Done => domain::TicketStatus::Done,
        models::TicketStatus::Inactive => domain::TicketStatus::Inactive,
    }
}

pub fn edge_kind_to_db(kind: domain::EdgeKind) -> models::EdgeKind {
    match kind {
        domain::EdgeKind::Origin => models::EdgeKind::Origin,
        domain::EdgeKind::Generated => models::EdgeKind::Generated,
        domain::EdgeKind::ClosedBy => models::EdgeKind::ClosedBy,
    }
}

pub fn edge_kind_from_db(kind: models::EdgeKind) -> domain::EdgeKind {
    match kind {
        models::EdgeKind::Origin => domain::EdgeKind::Origin,
        models::EdgeKind::Generated => domain::EdgeKind::Generated,
        models::EdgeKind::ClosedBy => domain::EdgeKind::ClosedBy,
    }
}

pub fn todo_status_to_db(status: domain::TodoStatus) -> models::TodoStatus {
    match status {
        domain::TodoStatus::Future => models::TodoStatus::Future,
        domain::TodoStatus::InProgress => models::TodoStatus::InProgress,
        domain::TodoStatus::Complete => models::TodoStatus::Complete,
        domain::TodoStatus::Paused => models::TodoStatus::Paused,
        domain::TodoStatus::RecordOnly => models::TodoStatus::RecordOnly,
    }
}

pub fn todo_status_from_db(status: models::TodoStatus) -> domain::TodoStatus {
    match status {
        models::TodoStatus::Future => domain::TodoStatus::Future,
        models::TodoStatus::InProgress => domain::TodoStatus::InProgress,
        models::TodoStatus::Complete => domain::TodoStatus::Complete,
        models::TodoStatus::Paused => domain::TodoStatus::Paused,
        models::TodoStatus::RecordOnly => domain::TodoStatus::RecordOnly,
    }
}

pub fn role_to_db(role: domain::SubAgentRole) -> models::SubAgentRole {
    match role {
        domain::SubAgentRole::BriefReviewer => models::SubAgentRole::BriefReviewer,
        domain::SubAgentRole::SpecWriter => models::SubAgentRole::SpecWriter,
        domain::SubAgentRole::SpecReviewer => models::SubAgentRole::SpecReviewer,
        domain::SubAgentRole::TaskBuilder => models::SubAgentRole::TaskBuilder,
        domain::SubAgentRole::TaskReviewer => models::SubAgentRole::TaskReviewer,
        domain::SubAgentRole::TaskExecutor => models::SubAgentRole::TaskExecutor,
        domain::SubAgentRole::TaskExecutorReviewer => models::SubAgentRole::TaskExecutorReviewer,
        domain::SubAgentRole::ReviewerBuilder => models::SubAgentRole::ReviewerBuilder,
        domain::SubAgentRole::ReviewerReviewer => models::SubAgentRole::ReviewerReviewer,
        domain::SubAgentRole::TestBuilder => models::SubAgentRole::TestBuilder,
        domain::SubAgentRole::TestReviewer => models::SubAgentRole::TestReviewer,
    }
}

pub fn role_from_db(role: models::SubAgentRole) -> domain::SubAgentRole {
    match role {
        models::SubAgentRole::BriefReviewer => domain::SubAgentRole::BriefReviewer,
        models::SubAgentRole::SpecWriter => domain::SubAgentRole::SpecWriter,
        models::SubAgentRole::SpecReviewer => domain::SubAgentRole::SpecReviewer,
        models::SubAgentRole::TaskBuilder => domain::SubAgentRole::TaskBuilder,
        models::SubAgentRole::TaskReviewer => domain::SubAgentRole::TaskReviewer,
        models::SubAgentRole::TaskExecutor => domain::SubAgentRole::TaskExecutor,
        models::SubAgentRole::TaskExecutorReviewer => domain::SubAgentRole::TaskExecutorReviewer,
        models::SubAgentRole::ReviewerBuilder => domain::SubAgentRole::ReviewerBuilder,
        models::SubAgentRole::ReviewerReviewer => domain::SubAgentRole::ReviewerReviewer,
        models::SubAgentRole::TestBuilder => domain::SubAgentRole::TestBuilder,
        models::SubAgentRole::TestReviewer => domain::SubAgentRole::TestReviewer,
    }
}

pub fn run_status_to_db(status: domain::RunStatus) -> models::RunStatus {
    match status {
        domain::RunStatus::Active => models::RunStatus::Active,
        domain::RunStatus::Paused => models::RunStatus::Paused,
        domain::RunStatus::Stalled => models::RunStatus::Stalled,
        domain::RunStatus::Completed => models::RunStatus::Completed,
    }
}

pub fn run_status_from_db(status: models::RunStatus) -> domain::RunStatus {
    match status {
        models::RunStatus::Active => domain::RunStatus::Active,
        models::RunStatus::Paused => domain::RunStatus::Paused,
        models::RunStatus::Stalled => domain::RunStatus::Stalled,
        models::RunStatus::Completed => domain::RunStatus::Completed,
    }
}

pub fn thinking_to_db(level: domain::ThinkingLevel) -> models::ThinkingLevel {
    match level {
        domain::ThinkingLevel::Default => models::ThinkingLevel::Default,
        domain::ThinkingLevel::High => models::ThinkingLevel::High,
    }
}

pub fn thinking_from_db(level: models::ThinkingLevel) -> domain::ThinkingLevel {
    match level {
        models::ThinkingLevel::Default => domain::ThinkingLevel::Default,
        models::ThinkingLevel::High => domain::ThinkingLevel::High,
    }
}

/// Map a domain dependency target to its stored column triple: kind plus
/// exactly one populated target column (the schema carries no check
/// constraint, so the repository boundary enforces the shape).
pub fn dependency_target_to_columns(
    target: &domain::DependencyTarget,
) -> (models::DependencyTargetKind, Option<String>, Option<String>) {
    match target {
        domain::DependencyTarget::Todo(id) => (models::DependencyTargetKind::Todo, Some(id.as_str().to_string()), None),
        domain::DependencyTarget::Ticket(reference) => {
            (models::DependencyTargetKind::Ticket, None, Some(reference.clone()))
        }
    }
}

/// Serialize an `EventKind` to its stored `(kind, stage)` pair. `stage` is
/// populated only for `StageTriggered` — the one variant that carries data.
pub fn event_kind_to_stored(kind: &domain::EventKind) -> (String, Option<String>) {
    match kind {
        domain::EventKind::TicketCreated => ("ticket_created".to_string(), None),
        domain::EventKind::HumanGreenLight => ("human_green_light".to_string(), None),
        domain::EventKind::StageTriggered(stage) => ("stage_triggered".to_string(), Some(stage_to_stored(*stage))),
        domain::EventKind::ArtifactVersionAppended => ("artifact_version_appended".to_string(), None),
        domain::EventKind::StagePromptVersionAppended => ("stage_prompt_version_appended".to_string(), None),
        domain::EventKind::TodoStatusChanged => ("todo_status_changed".to_string(), None),
        domain::EventKind::TodoCreated => ("todo_created".to_string(), None),
        domain::EventKind::TodoDescriptionUpdated => ("todo_description_updated".to_string(), None),
        domain::EventKind::Paused => ("paused".to_string(), None),
        domain::EventKind::Resumed => ("resumed".to_string(), None),
        domain::EventKind::MessageInjected => ("message_injected".to_string(), None),
        domain::EventKind::SubAgentSpawned => ("sub_agent_spawned".to_string(), None),
        domain::EventKind::SubAgentArchived => ("sub_agent_archived".to_string(), None),
        domain::EventKind::SubAgentRenamed => ("sub_agent_renamed".to_string(), None),
        domain::EventKind::ReviewerSignoffIteration => ("reviewer_signoff_iteration".to_string(), None),
        domain::EventKind::TicketClosed => ("ticket_closed".to_string(), None),
        domain::EventKind::TicketSoftDeleted => (TICKET_SOFT_DELETED.to_string(), None),
        domain::EventKind::TicketRestored => (TICKET_RESTORED.to_string(), None),
        domain::EventKind::ReworkTicketCreated => ("rework_ticket_created".to_string(), None),
        domain::EventKind::StallDetected => ("stall_detected".to_string(), None),
        domain::EventKind::StallRecoveryAttempted => ("stall_recovery_attempted".to_string(), None),
        domain::EventKind::ThinkingFallbackRecorded => ("thinking_fallback_recorded".to_string(), None),
        domain::EventKind::StageActionRefused => ("stage_action_refused".to_string(), None),
        domain::EventKind::AgentSpawnFailed => ("agent_spawn_failed".to_string(), None),
        domain::EventKind::ConfigChanged => ("config_changed".to_string(), None),
        domain::EventKind::OwningSessionArchived => ("owning_session_archived".to_string(), None),
        domain::EventKind::AgentRegistryChanged => ("agent_registry_changed".to_string(), None),
        domain::EventKind::AgentAssigned => ("agent_assigned".to_string(), None),
        domain::EventKind::SessionRecovered => ("session_recovered".to_string(), None),
    }
}

/// Parse a stored `(kind, stage)` pair back to an `EventKind`. Returns `None`
/// for unknown strings.
pub fn event_kind_from_stored(kind: &str, stage: Option<&str>) -> Option<domain::EventKind> {
    let parsed = match kind {
        "ticket_created" => domain::EventKind::TicketCreated,
        "human_green_light" => domain::EventKind::HumanGreenLight,
        "stage_triggered" => {
            let stage = stage.and_then(stage_from_stored)?;
            domain::EventKind::StageTriggered(stage)
        }
        "artifact_version_appended" => domain::EventKind::ArtifactVersionAppended,
        "stage_prompt_version_appended" => domain::EventKind::StagePromptVersionAppended,
        "todo_status_changed" => domain::EventKind::TodoStatusChanged,
        "todo_created" => domain::EventKind::TodoCreated,
        "todo_description_updated" => domain::EventKind::TodoDescriptionUpdated,
        "paused" => domain::EventKind::Paused,
        "resumed" => domain::EventKind::Resumed,
        "message_injected" => domain::EventKind::MessageInjected,
        "sub_agent_spawned" => domain::EventKind::SubAgentSpawned,
        "sub_agent_archived" => domain::EventKind::SubAgentArchived,
        "sub_agent_renamed" => domain::EventKind::SubAgentRenamed,
        "reviewer_signoff_iteration" => domain::EventKind::ReviewerSignoffIteration,
        "ticket_closed" => domain::EventKind::TicketClosed,
        TICKET_SOFT_DELETED => domain::EventKind::TicketSoftDeleted,
        TICKET_RESTORED => domain::EventKind::TicketRestored,
        "rework_ticket_created" => domain::EventKind::ReworkTicketCreated,
        "stall_detected" => domain::EventKind::StallDetected,
        "stall_recovery_attempted" => domain::EventKind::StallRecoveryAttempted,
        "thinking_fallback_recorded" => domain::EventKind::ThinkingFallbackRecorded,
        "stage_action_refused" => domain::EventKind::StageActionRefused,
        "agent_spawn_failed" => domain::EventKind::AgentSpawnFailed,
        "config_changed" => domain::EventKind::ConfigChanged,
        "owning_session_archived" => domain::EventKind::OwningSessionArchived,
        "agent_registry_changed" => domain::EventKind::AgentRegistryChanged,
        "agent_assigned" => domain::EventKind::AgentAssigned,
        "session_recovered" => domain::EventKind::SessionRecovered,
        _ => return None,
    };
    Some(parsed)
}

fn stage_to_stored(stage: domain::Stage) -> String {
    match stage {
        domain::Stage::Brief => "brief".to_string(),
        domain::Stage::Spec => "spec".to_string(),
        domain::Stage::Tasks => "tasks".to_string(),
        domain::Stage::Review => "review".to_string(),
        domain::Stage::Test => "test".to_string(),
        domain::Stage::Done => "done".to_string(),
    }
}

fn stage_from_stored(stage: &str) -> Option<domain::Stage> {
    match stage {
        "brief" => Some(domain::Stage::Brief),
        "spec" => Some(domain::Stage::Spec),
        "tasks" => Some(domain::Stage::Tasks),
        "review" => Some(domain::Stage::Review),
        "test" => Some(domain::Stage::Test),
        "done" => Some(domain::Stage::Done),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every `EventKind` variant — the R1 kinds plus the additive ones
    /// (`TicketSoftDeleted`/`TicketRestored`, `StageActionRefused`,
    /// `AgentSpawnFailed`, `ConfigChanged`, `OwningSessionArchived`,
    /// `TodoCreated`/`TodoDescriptionUpdated`, `AgentRegistryChanged`,
    /// `AgentAssigned`, `SessionRecovered`). `StageTriggered` covers every
    /// stage — the one variant that carries data.
    fn all_event_kinds() -> Vec<domain::EventKind> {
        let mut kinds = vec![
            domain::EventKind::TicketCreated,
            domain::EventKind::HumanGreenLight,
            domain::EventKind::ArtifactVersionAppended,
            domain::EventKind::StagePromptVersionAppended,
            domain::EventKind::TodoStatusChanged,
            domain::EventKind::TodoCreated,
            domain::EventKind::TodoDescriptionUpdated,
            domain::EventKind::Paused,
            domain::EventKind::Resumed,
            domain::EventKind::MessageInjected,
            domain::EventKind::SubAgentSpawned,
            domain::EventKind::SubAgentArchived,
            domain::EventKind::SubAgentRenamed,
            domain::EventKind::ReviewerSignoffIteration,
            domain::EventKind::TicketClosed,
            domain::EventKind::TicketSoftDeleted,
            domain::EventKind::TicketRestored,
            domain::EventKind::ReworkTicketCreated,
            domain::EventKind::StallDetected,
            domain::EventKind::StallRecoveryAttempted,
            domain::EventKind::ThinkingFallbackRecorded,
            domain::EventKind::StageActionRefused,
            domain::EventKind::AgentSpawnFailed,
            domain::EventKind::ConfigChanged,
            domain::EventKind::OwningSessionArchived,
            domain::EventKind::AgentRegistryChanged,
            domain::EventKind::AgentAssigned,
            domain::EventKind::SessionRecovered,
        ];
        for stage in [
            domain::Stage::Brief,
            domain::Stage::Spec,
            domain::Stage::Tasks,
            domain::Stage::Review,
            domain::Stage::Test,
            domain::Stage::Done,
        ] {
            kinds.push(domain::EventKind::StageTriggered(stage));
        }
        kinds
    }

    #[test]
    fn every_event_kind_round_trips_both_directions() {
        for kind in all_event_kinds() {
            let (stored, stage) = event_kind_to_stored(&kind);
            assert_eq!(
                event_kind_from_stored(&stored, stage.as_deref()),
                Some(kind),
                "{stored} round-trips"
            );
        }
    }

    #[test]
    fn unknown_stored_kinds_parse_to_none() {
        assert_eq!(event_kind_from_stored("not_a_kind", None), None);
        assert_eq!(event_kind_from_stored("", None), None);
    }

    #[test]
    fn stage_triggered_carries_its_stage_and_refuses_a_missing_one() {
        let (stored, stage) = event_kind_to_stored(&domain::EventKind::StageTriggered(domain::Stage::Tasks));
        assert_eq!(stored, "stage_triggered");
        assert_eq!(stage.as_deref(), Some("tasks"));
        assert_eq!(event_kind_from_stored("stage_triggered", None), None);
    }

    #[test]
    fn the_agent_registry_kinds_use_their_canonical_stored_strings() {
        // add-agent-registry D2: the canonical wire forms — the registry audit
        // and the ticket assignment, each mapped in both directions.
        assert_eq!(
            event_kind_to_stored(&domain::EventKind::AgentRegistryChanged).0,
            "agent_registry_changed"
        );
        assert_eq!(
            event_kind_to_stored(&domain::EventKind::AgentAssigned).0,
            "agent_assigned"
        );
        assert_eq!(
            event_kind_from_stored("agent_registry_changed", None),
            Some(domain::EventKind::AgentRegistryChanged)
        );
        assert_eq!(
            event_kind_from_stored("agent_assigned", None),
            Some(domain::EventKind::AgentAssigned)
        );
    }

    #[test]
    fn the_session_recovery_kind_uses_its_canonical_stored_string() {
        // add-session-recovery D8: the canonical wire form, mapped in both
        // directions — the one kind covering both recovery doors.
        assert_eq!(
            event_kind_to_stored(&domain::EventKind::SessionRecovered).0,
            "session_recovered"
        );
        assert_eq!(
            event_kind_from_stored("session_recovered", None),
            Some(domain::EventKind::SessionRecovered)
        );
    }
}
