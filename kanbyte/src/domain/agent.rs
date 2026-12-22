//! Agent orchestration domain: owning-agent pairing, roster naming, thinking
//! policy with recorded fallback, sign-off iteration, and herdr tab lifecycle
//! (agent-integration R1–R3; design decision 7).

use super::herdr::HerdrTabId;
use super::ticket::Stage;

/// Sub-agent roles from the per-stage roster table (agent-integration R3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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

impl SubAgentRole {
    /// The role's display name — the session identifier of the session-naming
    /// format (`{ref} {ticket type} {role display name}`; add-session-naming).
    pub fn display_name(self) -> &'static str {
        match self {
            SubAgentRole::BriefReviewer => "BRIEF-REVIEWER",
            SubAgentRole::SpecWriter => "SPEC-WRITER",
            SubAgentRole::SpecReviewer => "SPEC-REVIEWER",
            SubAgentRole::TaskBuilder => "TASK-BUILDER",
            SubAgentRole::TaskReviewer => "TASK-REVIEWER",
            SubAgentRole::TaskExecutor => "TASK-EXECUTOR",
            SubAgentRole::TaskExecutorReviewer => "TASK-EXECUTOR-REVIEWER",
            SubAgentRole::ReviewerBuilder => "REVIEWER-BUILDER",
            SubAgentRole::ReviewerReviewer => "REVIEWER-REVIEWER",
            SubAgentRole::TestBuilder => "TEST-BUILDER",
            SubAgentRole::TestReviewer => "TEST-REVIEWER",
        }
    }

    /// Reviewers run on high thinking "if available"; builders on default
    /// thinking (agent-integration R2; GLOSSARY "Thinking levels").
    pub fn is_reviewer(self) -> bool {
        matches!(
            self,
            SubAgentRole::BriefReviewer
                | SubAgentRole::SpecReviewer
                | SubAgentRole::TaskReviewer
                | SubAgentRole::TaskExecutorReviewer
                | SubAgentRole::ReviewerReviewer
                | SubAgentRole::TestReviewer
        )
    }
}

/// The work a roster is keyed by: ticket stages plus the Flow diagram's
/// execution activities. The Tasks ticket has two roster contexts — building
/// the task list (`Tasks`) and executing it (`ExecuteTasks`) — which the
/// spec lists as separate roster rows (agent-integration R3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RosterKey {
    Brief,
    Spec,
    Tasks,
    ExecuteTasks,
    ExecuteReview,
    ExecuteTest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ThinkingLevel {
    Default,
    High,
}

/// A recorded reviewer thinking-level fallback (agent-integration R2: "when
/// high thinking is unavailable the reviewer SHALL fall back to the best
/// available level and record the fallback as an event").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThinkingFallback {
    pub requested: ThinkingLevel,
    pub actual: ThinkingLevel,
}

/// The thinking level a role runs at, plus the fallback to record when the
/// requested level was unavailable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThinkingDecision {
    pub level: ThinkingLevel,
    pub fallback: Option<ThinkingFallback>,
}

pub trait Roster {
    /// Per-stage sub-agent roster table (agent-integration R3; GLOSSARY "Roster").
    fn roles_for(key: RosterKey) -> &'static [SubAgentRole];

    /// Sub-agent session naming: `{ref} {ticket type} {role display name}`
    /// (agent-integration R2/R3; add-session-naming — the ticket type is the
    /// ticket's stage in title case, the session identifier the role's display
    /// name; the old agent-chosen name element dropped out).
    fn session_name(reference: &str, stage: Stage, role: SubAgentRole) -> String {
        format!("{reference} {} {}", stage.ticket_type(), role.display_name())
    }

    /// Thinking policy (agent-integration R2): builders always run on default
    /// thinking; reviewers run on high thinking when available, otherwise on
    /// the best available level with the fallback recorded.
    fn thinking_for(role: SubAgentRole, high_available: bool) -> ThinkingDecision {
        if role.is_reviewer() && high_available {
            ThinkingDecision {
                level: ThinkingLevel::High,
                fallback: None,
            }
        } else if role.is_reviewer() {
            ThinkingDecision {
                level: ThinkingLevel::Default,
                fallback: Some(ThinkingFallback {
                    requested: ThinkingLevel::High,
                    actual: ThinkingLevel::Default,
                }),
            }
        } else {
            ThinkingDecision {
                level: ThinkingLevel::Default,
                fallback: None,
            }
        }
    }
}

/// The standard roster implementation: the fixed per-stage table from
/// agent-integration R3. Later phases may add engine-specific implementations;
/// the swap test pattern from B8 applies.
pub struct StandardRoster;

impl Roster for StandardRoster {
    fn roles_for(key: RosterKey) -> &'static [SubAgentRole] {
        match key {
            RosterKey::Brief => &[SubAgentRole::BriefReviewer],
            RosterKey::Spec => &[SubAgentRole::SpecWriter, SubAgentRole::SpecReviewer],
            RosterKey::Tasks => &[SubAgentRole::TaskBuilder, SubAgentRole::TaskReviewer],
            RosterKey::ExecuteTasks => &[SubAgentRole::TaskExecutor, SubAgentRole::TaskExecutorReviewer],
            RosterKey::ExecuteReview => &[SubAgentRole::ReviewerBuilder, SubAgentRole::ReviewerReviewer],
            RosterKey::ExecuteTest => &[SubAgentRole::TestBuilder, SubAgentRole::TestReviewer],
        }
    }
}

/// The owning KanByte agent's session name: `{ref} Brief KANBYTE`
/// (agent-integration R1; add-session-naming D3) — the chain root is always a
/// Brief ticket, so the ticket type is fixed at `Brief` and the session
/// identifier is `KANBYTE` (the flow diagram's vocabulary for the owning agent).
/// The name is FIXED at acceptance: it does NOT churn across stage transitions
/// (the lifetime agent keeps one identity — align-agent-lifecycle D1).
pub fn owning_session_name(reference: &str) -> String {
    format!("{reference} {} KANBYTE", Stage::Brief.ticket_type())
}

/// One execution attempt of a stage ticket (GLOSSARY "AgentRun").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RunStatus {
    Active,
    Paused,
    Stalled,
    Completed,
}

pub trait AgentRun {
    fn run_id(&self) -> u64;

    /// The ticket this run executes. The owning-agent pairing is discoverable
    /// through this reference plus the ticket's event history (agent-integration
    /// R1; design decision 5).
    fn ticket_reference(&self) -> &str;

    /// `None` for the owning KanByte agent's run; `Some(role)` for a roster
    /// sub-agent run.
    fn role(&self) -> Option<SubAgentRole>;

    fn session_name(&self) -> &str;

    fn status(&self) -> RunStatus;

    fn set_status(&mut self, status: RunStatus);

    fn error(&self) -> Option<&str>;

    fn record_error(&mut self, error: &str);

    fn thinking(&self) -> ThinkingLevel;

    /// The recorded thinking-level fallback, when high thinking was unavailable.
    fn thinking_fallback(&self) -> Option<ThinkingFallback>;

    fn record_thinking_fallback(&mut self, fallback: ThinkingFallback);

    /// Reviewer sign-off iteration counter; the stage iterates until the
    /// reviewer signs off, and each iteration is logged (agent-integration R2).
    fn signoff_iterations(&self) -> u32;

    fn record_signoff_iteration(&mut self);

    /// Liveness: runs heartbeat while active; the supervisor sweep counts
    /// silence (agent-integration R5; phase D owns the timeout policy).
    fn heartbeat_count(&self) -> u32;

    fn record_heartbeat(&mut self);

    /// The herdr tab hosting this run's session (design decision 7).
    fn herdr_tab(&self) -> Option<HerdrTabId>;

    fn attach_herdr_tab(&mut self, tab: HerdrTabId);

    fn clear_herdr_tab(&mut self);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::herdr::{Herdr, HerdrWorkspaceId};

    struct InMemoryAgentRun {
        run_id: u64,
        ticket_reference: String,
        role: Option<SubAgentRole>,
        session_name: String,
        status: RunStatus,
        error: Option<String>,
        thinking: ThinkingLevel,
        thinking_fallback: Option<ThinkingFallback>,
        signoff_iterations: u32,
        heartbeat_count: u32,
        herdr_tab: Option<HerdrTabId>,
    }

    impl InMemoryAgentRun {
        fn owning(run_id: u64, ticket_reference: &str) -> Self {
            Self {
                run_id,
                ticket_reference: ticket_reference.to_string(),
                role: None,
                session_name: owning_session_name(ticket_reference),
                status: RunStatus::Active,
                error: None,
                thinking: ThinkingLevel::Default,
                thinking_fallback: None,
                signoff_iterations: 0,
                heartbeat_count: 0,
                herdr_tab: None,
            }
        }

        fn sub_agent(
            run_id: u64,
            ticket_reference: &str,
            stage: Stage,
            role: SubAgentRole,
            decision: ThinkingDecision,
        ) -> Self {
            Self {
                run_id,
                ticket_reference: ticket_reference.to_string(),
                role: Some(role),
                session_name: StandardRoster::session_name(ticket_reference, stage, role),
                status: RunStatus::Active,
                error: None,
                thinking: decision.level,
                thinking_fallback: decision.fallback,
                signoff_iterations: 0,
                heartbeat_count: 0,
                herdr_tab: None,
            }
        }
    }

    impl AgentRun for InMemoryAgentRun {
        fn run_id(&self) -> u64 {
            self.run_id
        }
        fn ticket_reference(&self) -> &str {
            &self.ticket_reference
        }
        fn role(&self) -> Option<SubAgentRole> {
            self.role
        }
        fn session_name(&self) -> &str {
            &self.session_name
        }
        fn status(&self) -> RunStatus {
            self.status
        }
        fn set_status(&mut self, status: RunStatus) {
            self.status = status;
        }
        fn error(&self) -> Option<&str> {
            self.error.as_deref()
        }
        fn record_error(&mut self, error: &str) {
            self.error = Some(error.to_string());
        }
        fn thinking(&self) -> ThinkingLevel {
            self.thinking
        }
        fn thinking_fallback(&self) -> Option<ThinkingFallback> {
            self.thinking_fallback
        }
        fn record_thinking_fallback(&mut self, fallback: ThinkingFallback) {
            self.thinking_fallback = Some(fallback);
        }
        fn signoff_iterations(&self) -> u32 {
            self.signoff_iterations
        }
        fn record_signoff_iteration(&mut self) {
            self.signoff_iterations += 1;
        }
        fn heartbeat_count(&self) -> u32 {
            self.heartbeat_count
        }
        fn record_heartbeat(&mut self) {
            self.heartbeat_count += 1;
        }
        fn herdr_tab(&self) -> Option<HerdrTabId> {
            self.herdr_tab
        }
        fn attach_herdr_tab(&mut self, tab: HerdrTabId) {
            self.herdr_tab = Some(tab);
        }
        fn clear_herdr_tab(&mut self) {
            self.herdr_tab = None;
        }
    }

    /// The roster table exactly as agent-integration R3 lists it.
    const ALL_ROLES: &[SubAgentRole] = &[
        SubAgentRole::BriefReviewer,
        SubAgentRole::SpecWriter,
        SubAgentRole::SpecReviewer,
        SubAgentRole::TaskBuilder,
        SubAgentRole::TaskReviewer,
        SubAgentRole::TaskExecutor,
        SubAgentRole::TaskExecutorReviewer,
        SubAgentRole::ReviewerBuilder,
        SubAgentRole::ReviewerReviewer,
        SubAgentRole::TestBuilder,
        SubAgentRole::TestReviewer,
    ];

    struct RecordingHerdr {
        opened: Vec<(String, String)>,
        opened_in: Vec<HerdrWorkspaceId>,
        closed: Vec<HerdrTabId>,
        closed_workspaces: Vec<String>,
        archived: Vec<String>,
        workspaces: Vec<(String, HerdrWorkspaceId)>,
        next_tab_id: u64,
        next_workspace_id: u64,
    }

    impl RecordingHerdr {
        fn new() -> Self {
            Self {
                opened: Vec::new(),
                opened_in: Vec::new(),
                closed: Vec::new(),
                closed_workspaces: Vec::new(),
                archived: Vec::new(),
                workspaces: Vec::new(),
                next_tab_id: 1,
                next_workspace_id: 1,
            }
        }
    }

    impl Herdr for RecordingHerdr {
        fn ensure_workspace(&mut self, ticket_ref: &str) -> HerdrWorkspaceId {
            // One workspace per reference: a repeat ensure reuses the handle
            // (idempotency, add-herdr-ticket-workspaces D1).
            if let Some((_, workspace)) = self.workspaces.iter().find(|(seen, _)| seen == ticket_ref) {
                return *workspace;
            }
            let workspace = HerdrWorkspaceId::new(self.next_workspace_id);
            self.next_workspace_id += 1;
            self.workspaces.push((ticket_ref.to_string(), workspace));
            workspace
        }

        fn open_tab_in_workspace(
            &mut self,
            workspace: HerdrWorkspaceId,
            session_name: &str,
            session_id: &str,
        ) -> HerdrTabId {
            self.opened_in.push(workspace);
            self.opened.push((session_name.to_string(), session_id.to_string()));
            let tab = HerdrTabId::new(self.next_tab_id);
            self.next_tab_id += 1;
            tab
        }
        fn close_tab(&mut self, tab: HerdrTabId) {
            self.closed.push(tab);
        }
        fn close_workspace(&mut self, ticket_ref: &str) {
            self.closed_workspaces.push(ticket_ref.to_string());
        }
        fn archive_session(&mut self, session_name: &str) {
            self.archived.push(session_name.to_string());
        }
    }

    #[test]
    fn roster_table_matches_the_spec_per_stage() {
        assert_eq!(
            StandardRoster::roles_for(RosterKey::Brief),
            [SubAgentRole::BriefReviewer]
        );
        assert_eq!(
            StandardRoster::roles_for(RosterKey::Spec),
            [SubAgentRole::SpecWriter, SubAgentRole::SpecReviewer]
        );
        assert_eq!(
            StandardRoster::roles_for(RosterKey::Tasks),
            [SubAgentRole::TaskBuilder, SubAgentRole::TaskReviewer]
        );
        assert_eq!(
            StandardRoster::roles_for(RosterKey::ExecuteTasks),
            [SubAgentRole::TaskExecutor, SubAgentRole::TaskExecutorReviewer]
        );
        assert_eq!(
            StandardRoster::roles_for(RosterKey::ExecuteReview),
            [SubAgentRole::ReviewerBuilder, SubAgentRole::ReviewerReviewer]
        );
        assert_eq!(
            StandardRoster::roles_for(RosterKey::ExecuteTest),
            [SubAgentRole::TestBuilder, SubAgentRole::TestReviewer]
        );
    }

    #[test]
    fn every_role_appears_exactly_once_across_the_table() {
        let mut seen: Vec<SubAgentRole> = Vec::new();
        for key in [
            RosterKey::Brief,
            RosterKey::Spec,
            RosterKey::Tasks,
            RosterKey::ExecuteTasks,
            RosterKey::ExecuteReview,
            RosterKey::ExecuteTest,
        ] {
            for role in StandardRoster::roles_for(key) {
                assert!(!seen.contains(role), "{role:?} appears more than once");
                seen.push(*role);
            }
        }
        assert_eq!(seen.len(), ALL_ROLES.len());
        for role in ALL_ROLES {
            assert!(seen.contains(role), "{role:?} is missing from the roster table");
        }
    }

    #[test]
    fn roster_session_names_follow_the_session_naming_format() {
        let expected = [
            (SubAgentRole::BriefReviewer, "BRIEF-REVIEWER"),
            (SubAgentRole::SpecWriter, "SPEC-WRITER"),
            (SubAgentRole::SpecReviewer, "SPEC-REVIEWER"),
            (SubAgentRole::TaskBuilder, "TASK-BUILDER"),
            (SubAgentRole::TaskReviewer, "TASK-REVIEWER"),
            (SubAgentRole::TaskExecutor, "TASK-EXECUTOR"),
            (SubAgentRole::TaskExecutorReviewer, "TASK-EXECUTOR-REVIEWER"),
            (SubAgentRole::ReviewerBuilder, "REVIEWER-BUILDER"),
            (SubAgentRole::ReviewerReviewer, "REVIEWER-REVIEWER"),
            (SubAgentRole::TestBuilder, "TEST-BUILDER"),
            (SubAgentRole::TestReviewer, "TEST-REVIEWER"),
        ];

        for (role, in_caps) in expected {
            assert_eq!(
                StandardRoster::session_name("KB-7", Stage::Tasks, role),
                format!("KB-7 Tasks {in_caps}")
            );
            assert_eq!(role.display_name(), in_caps);
        }
    }

    #[test]
    fn owning_session_is_reference_brief_kanbyte() {
        // The root type is fixed at Brief (chains always root at Brief) and
        // the identifier KANBYTE — fixed at acceptance, no per-stage churn.
        assert_eq!(owning_session_name("KB-7"), "KB-7 Brief KANBYTE");
    }

    #[test]
    fn session_names_are_collision_free_for_stage_spawns() {
        // Within a ticket each role spawns once per stage (the idempotency
        // guards stand), so every `{ref} {type} {role}` name is collision-free
        // across a ticket's stage spawns — including the Tasks ticket's two
        // roster contexts (building vs executing the task list).
        let mut names: Vec<String> = Vec::new();
        for (stage, roles) in [
            (Stage::Brief, StandardRoster::roles_for(RosterKey::Brief)),
            (Stage::Spec, StandardRoster::roles_for(RosterKey::Spec)),
            (Stage::Tasks, StandardRoster::roles_for(RosterKey::Tasks)),
            (Stage::Tasks, StandardRoster::roles_for(RosterKey::ExecuteTasks)),
            (Stage::Review, StandardRoster::roles_for(RosterKey::ExecuteReview)),
            (Stage::Test, StandardRoster::roles_for(RosterKey::ExecuteTest)),
        ] {
            for role in roles {
                let name = StandardRoster::session_name("KB-7", stage, *role);
                assert!(!names.contains(&name), "{name} collides within the ticket");
                names.push(name);
            }
        }

        // Rework loops mint a NEW reference, so the rework ticket's sessions
        // carry the new ref — the reference is the collision boundary.
        assert_ne!(
            StandardRoster::session_name("KB-8", Stage::Tasks, SubAgentRole::TaskBuilder),
            StandardRoster::session_name("KB-7", Stage::Tasks, SubAgentRole::TaskBuilder)
        );

        // Scope note (add-session-recovery D8): a restart's regeneration
        // REUSES the run's session name on purpose — kanbyte looks runs up by
        // id/ticket-reference/role, never by name, so same-name runs on a
        // ticket after a restart are expected; the uniqueness above scopes to
        // stage spawns.
    }

    #[test]
    fn builders_run_on_default_and_reviewers_on_high_if_available() {
        let high = StandardRoster::thinking_for(SubAgentRole::SpecReviewer, true);
        assert_eq!(high.level, ThinkingLevel::High);
        assert_eq!(high.fallback, None);

        let fallback = StandardRoster::thinking_for(SubAgentRole::SpecReviewer, false);
        assert_eq!(fallback.level, ThinkingLevel::Default);
        assert_eq!(
            fallback.fallback,
            Some(ThinkingFallback {
                requested: ThinkingLevel::High,
                actual: ThinkingLevel::Default
            })
        );

        for high_available in [true, false] {
            let builder = StandardRoster::thinking_for(SubAgentRole::TaskBuilder, high_available);
            assert_eq!(builder.level, ThinkingLevel::Default);
            assert_eq!(builder.fallback, None);
        }
    }

    #[test]
    fn reviewer_classification_covers_every_reviewer_role() {
        let reviewers = [
            SubAgentRole::BriefReviewer,
            SubAgentRole::SpecReviewer,
            SubAgentRole::TaskReviewer,
            SubAgentRole::TaskExecutorReviewer,
            SubAgentRole::ReviewerReviewer,
            SubAgentRole::TestReviewer,
        ];
        for role in reviewers {
            assert!(role.is_reviewer(), "{role:?} should be a reviewer");
        }

        let builders = [
            SubAgentRole::SpecWriter,
            SubAgentRole::TaskBuilder,
            SubAgentRole::TaskExecutor,
            SubAgentRole::ReviewerBuilder,
            SubAgentRole::TestBuilder,
        ];
        for role in builders {
            assert!(!role.is_reviewer(), "{role:?} should be a builder");
        }
    }

    #[test]
    fn owning_and_sub_agent_runs_pair_with_the_ticket_through_history() {
        let owner = InMemoryAgentRun::owning(1, "KB-7");
        let executor = InMemoryAgentRun::sub_agent(
            2,
            "KB-7",
            Stage::Tasks,
            SubAgentRole::TaskExecutor,
            StandardRoster::thinking_for(SubAgentRole::TaskExecutor, true),
        );

        assert_eq!(owner.role(), None);
        assert_eq!(owner.session_name(), "KB-7 Brief KANBYTE");
        assert_eq!(executor.role(), Some(SubAgentRole::TaskExecutor));
        assert_eq!(executor.session_name(), "KB-7 Tasks TASK-EXECUTOR");
        assert_eq!(owner.ticket_reference(), executor.ticket_reference());
    }

    #[test]
    fn runs_carry_status_error_and_heartbeats() {
        let mut run = InMemoryAgentRun::owning(1, "KB-7");
        assert_eq!(run.status(), RunStatus::Active);

        run.record_heartbeat();
        run.record_heartbeat();
        assert_eq!(run.heartbeat_count(), 2);

        run.set_status(RunStatus::Paused);
        assert_eq!(run.status(), RunStatus::Paused);
        run.set_status(RunStatus::Stalled);
        assert_eq!(run.status(), RunStatus::Stalled);

        run.record_error("heartbeat timeout");
        assert_eq!(run.error(), Some("heartbeat timeout"));

        run.set_status(RunStatus::Completed);
        assert_eq!(run.status(), RunStatus::Completed);
    }

    #[test]
    fn signoff_iterations_count_until_the_reviewer_signs_off() {
        let mut run = InMemoryAgentRun::sub_agent(
            2,
            "KB-7",
            Stage::Spec,
            SubAgentRole::SpecReviewer,
            StandardRoster::thinking_for(SubAgentRole::SpecReviewer, true),
        );
        assert_eq!(run.signoff_iterations(), 0);

        run.record_signoff_iteration();
        run.record_signoff_iteration();
        run.record_signoff_iteration();

        assert_eq!(run.signoff_iterations(), 3);
    }

    #[test]
    fn thinking_fallback_is_recorded_on_the_run() {
        let decision = StandardRoster::thinking_for(SubAgentRole::TestReviewer, false);
        let mut run = InMemoryAgentRun::sub_agent(3, "KB-7", Stage::Test, SubAgentRole::TestReviewer, decision);
        assert_eq!(run.thinking(), ThinkingLevel::Default);
        assert_eq!(
            run.thinking_fallback(),
            Some(ThinkingFallback {
                requested: ThinkingLevel::High,
                actual: ThinkingLevel::Default
            })
        );

        run.record_thinking_fallback(ThinkingFallback {
            requested: ThinkingLevel::High,
            actual: ThinkingLevel::Default,
        });
        assert!(run.thinking_fallback().is_some());
    }

    #[test]
    fn herdr_tab_lifecycle_spawns_iterates_then_archives_on_advance() {
        let mut herdr = RecordingHerdr::new();
        // The ticket's workspace is ensured once; every tab lands inside it
        // (add-herdr-ticket-workspaces D1).
        let workspace = herdr.ensure_workspace("KB-7");
        let mut owner = InMemoryAgentRun::owning(1, "KB-7");
        owner.attach_herdr_tab(herdr.open_tab_in_workspace(workspace, owner.session_name(), "ses_7_owner"));

        // Spawn the ExecuteTasks roster just after the owning agent, each on
        // its own tab (agent-integration R2). The ticket's stage (Tasks) is
        // the type element of the session name.
        let mut roster_runs = Vec::new();
        for (index, role) in StandardRoster::roles_for(RosterKey::ExecuteTasks).iter().enumerate() {
            let agent_name = if role.is_reviewer() { "bo" } else { "ada" };
            let mut run = InMemoryAgentRun::sub_agent(
                index as u64 + 2,
                "KB-7",
                Stage::Tasks,
                *role,
                StandardRoster::thinking_for(*role, false),
            );
            run.attach_herdr_tab(herdr.open_tab_in_workspace(
                workspace,
                run.session_name(),
                &format!("ses_7_{agent_name}"),
            ));
            roster_runs.push(run);
        }
        assert_eq!(
            herdr.opened,
            [
                ("KB-7 Brief KANBYTE".to_string(), "ses_7_owner".to_string()),
                ("KB-7 Tasks TASK-EXECUTOR".to_string(), "ses_7_ada".to_string()),
                ("KB-7 Tasks TASK-EXECUTOR-REVIEWER".to_string(), "ses_7_bo".to_string()),
            ],
            "each tab binds its own session — the owner's and the roster's"
        );

        // The reviewer fell back (high unavailable) and iterations are logged
        // until sign-off (agent-integration R2).
        let reviewer = roster_runs.last().unwrap();
        assert_eq!(reviewer.thinking(), ThinkingLevel::Default);
        assert!(reviewer.thinking_fallback().is_some());
        for _ in 0..2 {
            roster_runs.last_mut().unwrap().record_signoff_iteration();
        }
        assert_eq!(roster_runs.last().unwrap().signoff_iterations(), 2);

        // Stage advance: archive the previous stage's sub-agents and close
        // their tabs; the owning agent's tab survives (agent-integration R4).
        for run in &roster_runs {
            herdr.archive_session(run.session_name());
            herdr.close_tab(run.herdr_tab().unwrap());
        }
        assert_eq!(
            herdr.archived,
            ["KB-7 Tasks TASK-EXECUTOR", "KB-7 Tasks TASK-EXECUTOR-REVIEWER"]
        );
        assert_eq!(
            herdr.closed,
            vec![roster_runs[0].herdr_tab().unwrap(), roster_runs[1].herdr_tab().unwrap()]
        );
        assert!(owner.herdr_tab().is_some());
    }
}
