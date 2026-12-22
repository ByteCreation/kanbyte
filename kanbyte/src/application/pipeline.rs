//! Pipeline engine (task 4.2; D2): the core orchestrator over the ticket
//! chain (pipeline-orchestration R1–R5; ticket-lifecycle R2/R5/R7;
//! artifacts-and-todos R7).
//!
//! The engine composes the Phase C repositories and the D-part-1 services:
//! every event is emitted through [`EventLogService::record`] (the hub —
//! nothing else writes events here), rework artifacts are seeded through
//! [`ArtifactService`], and chain lineage is persisted through
//! [`ChainRepository`]. Every entry point takes an [`Actor`] so Phase E can
//! wire the Web UI path (`HumanUi`) and the Overseer API path
//! (`OverseerAgent`) with identical state changes; the event log records the
//! channel (pipeline-orchestration R6).
//!
//! Mechanics (build-plan D2, line 59):
//!
//! - **Chain generation/closure** (R1): a stage trigger generates the
//!   successor ticket and closes the predecessor (Spec closes Brief; Tasks
//!   closes Spec; Review closes Tasks; Test closes Review; Done closes Test),
//!   emitting the trigger (`StageTriggered`), creation (`TicketCreated` /
//!   `ReworkTicketCreated`), and closure (`TicketClosed`) events.
//! - **Green-light gate** (R2): spec generation requires the human green-light
//!   event on the Brief ticket; without it the action is refused and a
//!   [`EventKind::StageActionRefused`] event is logged (additive variant —
//!   FLAG D2). Gated stops are never auto-recovered: every attempt is
//!   explicit, and only the gate event releases progression.
//! - **Rework cycles** (R3): a review outcome generates EITHER the Test ticket
//!   OR a new Tasks ticket carrying the review gaps; a test outcome generates
//!   EITHER the Done ticket OR a new Tasks ticket carrying the failed-test
//!   gaps. Rework todos carry lineage to the findings (R7). Stage types may
//!   recur; chains are graphs, not lines (cycle-safe traversal).
//! - **Ungated auto-advance** (R4/R5): when the Tasks stage completes — all
//!   actionable todos `Complete`, the engine-observable completion — the
//!   Review action is auto-triggered with actor `auto`
//!   (`StageTriggered(Review)` + [`Actor::Auto`]), continuing until the next
//!   gate or terminal state. Review/Test completion is outcome-driven (an
//!   external decision signal, not engine-observable state), so those
//!   transitions are explicit entry points carrying the caller's actor
//!   channel — auto-advancing them would erase the deciding actor's channel
//!   (R6). After the auto-triggered Review ticket is generated the chain
//!   stops: its completion awaits [`PipelineEngine::record_review_outcome`].
//! - **Predecessor marked in-progress** (ticket-lifecycle R2; design.md known
//!   deviation): triggering a stage's execution marks THAT ticket
//!   `InProgress` until its successor is generated — Test execution marks the
//!   TEST ticket (the Flow.drawio lane-6 "Review ticket" label is a diagram
//!   typo; Review is already closed by then).
//! - **Done terminal** (ticket-lifecycle R5): a Done ticket is born terminal;
//!   no further action is accepted on it (plain 409 errors) and all of its
//!   data stays queryable.
//! - **Idempotent transitions**: a retry of a completed transition returns
//!   the already-generated successor without duplicating tickets, artifacts,
//!   or events. Refused attempts (gate or precondition) log one refusal event
//!   per attempt and never change state.
//! - **Restart via Brief** (ticket-lifecycle R7): the Brief action on any
//!   non-terminal card generates a NEW Brief ticket seeded with everything
//!   learned across the existing chain, preserving ALL existing tickets and
//!   their history.

use crate::application::artifacts::ArtifactService;
use crate::application::event_log::EventLogService;
use crate::domain::{
    Actor, EdgeKind, EventKind, Stage, Ticket as TicketTrait, TicketChain, TicketStatus, TodoId, TodoStatus,
};
use crate::infra::sqlite::artifacts::ArtifactRepository;
use crate::infra::sqlite::chain::ChainRepository;
use crate::infra::sqlite::tickets::{NewTicket, TicketRepository, TicketView};
use crate::infra::sqlite::todos::TodoRepository;

/// The outcome of a Review/Test-stage decision (pipeline-orchestration R3).
#[derive(Clone, Debug, PartialEq)]
pub enum StageOutcome {
    /// The stage passed: generate the next stage ticket — Test for Review,
    /// Done (terminal) for Test.
    Advance,
    /// The stage found gaps: generate a rework Tasks ticket. `summary` seeds
    /// the rework ticket's artifact; `findings` are the finding todos (review
    /// gaps / failed tests, record-only per artifacts-and-todos R3) that
    /// caused the rework — each gains a new todo on the rework ticket carrying
    /// lineage to the finding (R7). At least one finding is required: rework
    /// tickets MUST carry new todos.
    Rework { summary: String, findings: Vec<TodoId> },
}

/// The pipeline engine: chain generation/closure, the green-light gate,
/// rework cycles, ungated auto-advance, the in-progress marking rule, the
/// Done terminal, and restart via Brief. State changes go through the Phase C
/// repositories; events go exclusively through [`EventLogService`].
#[derive(Clone, Copy, Debug, Default)]
pub struct PipelineEngine {
    tickets: TicketRepository,
    chains: ChainRepository,
    todos: TodoRepository,
    artifacts: ArtifactRepository,
    artifact_service: ArtifactService,
    events: EventLogService,
}

impl PipelineEngine {
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates the opening Brief ticket (ticket-lifecycle R1) — the chain
    /// root. Both channels can call it; the creation event records the actor
    /// channel. The engine mints the stable reference; title/description/tags
    /// are populated by the caller (agent or API consumer).
    pub async fn create_brief(
        &self,
        title: &str,
        description: &str,
        tags: Vec<String>,
        actor: Actor,
    ) -> laravel::Result<TicketView> {
        let brief = self
            .tickets
            .create(NewTicket {
                title: title.to_string(),
                description: description.to_string(),
                stage: Stage::Brief,
                tags,
            })
            .await?;
        self.events
            .record(
                brief.reference(),
                EventKind::TicketCreated,
                actor,
                format!("Brief ticket {} created", brief.reference()),
            )
            .await?;
        Ok(brief)
    }

    /// The human green-light gate (pipeline-orchestration R2): records the
    /// explicit green-light event and makes the Brief ticket eligible for
    /// spec generation. The Web UI Green Light control passes
    /// [`Actor::HumanUi`]; the event log records the channel. Idempotent: a
    /// retry on an already-green-lit ticket is a no-op that never duplicates
    /// the gate event.
    pub async fn green_light(&self, brief_ref: &str, actor: Actor) -> laravel::Result<TicketView> {
        let brief = self.require_actionable(brief_ref).await?;
        self.ensure_stage(&brief, Stage::Brief, "green light")?;
        match brief.status {
            TicketStatus::GreenLit => Ok(brief),
            TicketStatus::Pending => {
                self.tickets.set_status(brief_ref, TicketStatus::GreenLit).await?;
                self.events
                    .record(
                        brief_ref,
                        EventKind::HumanGreenLight,
                        actor,
                        "human green light recorded — ticket eligible for spec generation",
                    )
                    .await?;
                self.require_ticket(brief_ref).await
            }
            status => Err(laravel::abort_with(
                409,
                format!("green light requires a Pending Brief ticket; {brief_ref} is {status:?}"),
            )),
        }
    }

    /// Create Spec trigger (pipeline-orchestration R1/R2): generates the Spec
    /// ticket and closes the Brief ticket, emitting the trigger, creation,
    /// and closure events through the hub. GATED: the Brief ticket must carry
    /// the human green light — without it the action is refused and a
    /// [`EventKind::StageActionRefused`] event is logged. Gated stops are
    /// never auto-recovered: this entry point is only ever called explicitly.
    /// Idempotent: a retry after success returns the already-generated Spec
    /// ticket without duplicating it.
    pub async fn create_spec(&self, brief_ref: &str, actor: Actor) -> laravel::Result<TicketView> {
        let brief = self.require_actionable(brief_ref).await?;
        self.ensure_stage(&brief, Stage::Brief, "create spec")?;
        if brief.status == TicketStatus::Closed {
            return self.existing_successor(brief_ref).await;
        }
        if brief.status != TicketStatus::GreenLit {
            self.events
                .record(
                    brief_ref,
                    EventKind::StageActionRefused,
                    actor,
                    "create spec refused: Brief ticket has no human green light",
                )
                .await?;
            return Err(laravel::abort_with(
                422,
                format!(
                    "create spec refused on {brief_ref}: the Brief ticket requires a human green light before spec generation"
                ),
            ));
        }
        self.generate_successor(&brief, Stage::Spec, TicketStatus::Pending, actor)
            .await
    }

    /// Create Tasks trigger (ungated — the gate set is the human green light
    /// and the terminal Done state only): generates the Tasks ticket and
    /// closes the Spec ticket. Idempotent on retry.
    pub async fn create_tasks(&self, spec_ref: &str, actor: Actor) -> laravel::Result<TicketView> {
        let spec = self.require_actionable(spec_ref).await?;
        self.ensure_stage(&spec, Stage::Spec, "create tasks")?;
        if spec.status == TicketStatus::Closed {
            return self.existing_successor(spec_ref).await;
        }
        self.generate_successor(&spec, Stage::Tasks, TicketStatus::Pending, actor)
            .await
    }

    /// Starts a stage's execution (the Go control): marks the ticket
    /// `InProgress` until its successor ticket is generated
    /// (ticket-lifecycle R2 — the predecessor is marked in-progress while its
    /// stage actions run). The execution phases are Tasks, Review, and Test;
    /// per the design.md known deviation, triggering Test execution marks the
    /// TEST ticket in-progress (the Flow.drawio lane-6 "Review ticket" label
    /// is a diagram typo — Review is already closed by then). Idempotent: Go
    /// while already InProgress is a no-op that never duplicates the trigger
    /// event.
    pub async fn start_execution(&self, ticket_ref: &str, actor: Actor) -> laravel::Result<TicketView> {
        let ticket = self.require_actionable(ticket_ref).await?;
        if !matches!(ticket.stage, Stage::Tasks | Stage::Review | Stage::Test) {
            return Err(laravel::abort_with(
                422,
                format!("{:?} tickets have no execution phase to start", ticket.stage),
            ));
        }
        match ticket.status {
            TicketStatus::InProgress => Ok(ticket),
            TicketStatus::Pending => {
                self.tickets.set_status(ticket_ref, TicketStatus::InProgress).await?;
                self.events
                    .record(
                        ticket_ref,
                        EventKind::StageTriggered(ticket.stage),
                        actor,
                        format!("{:?} execution triggered", ticket.stage),
                    )
                    .await?;
                self.require_ticket(ticket_ref).await
            }
            status => Err(laravel::abort_with(
                409,
                format!("execution can only start on a Pending ticket; {ticket_ref} is {status:?}"),
            )),
        }
    }

    /// Auto-advance driver (pipeline-orchestration R4): reports that the
    /// Tasks-stage execution is complete. The engine verifies every actionable
    /// todo on the ticket is `Complete` (record-only todos are findings/notes,
    /// display-only — artifacts-and-todos R3 — and never block or count),
    /// then AUTO-triggers the Review action with actor `auto`: the trigger
    /// event is `StageTriggered(Review)` with [`Actor::Auto`], and the whole
    /// auto-triggered transition carries the auto channel. `actor` is the
    /// channel reporting the completion; it is recorded on the refusal event
    /// when the precondition is not met.
    ///
    /// Auto-advance continues until the next gate or terminal state: after the
    /// Review ticket is generated the chain stops, because Review completion
    /// is an outcome decision ([`PipelineEngine::record_review_outcome`]),
    /// not engine-observable state. Idempotent on retry.
    pub async fn on_tasks_execution_complete(&self, tasks_ref: &str, actor: Actor) -> laravel::Result<TicketView> {
        let tasks = self.require_actionable(tasks_ref).await?;
        self.ensure_stage(&tasks, Stage::Tasks, "tasks execution completion")?;
        if tasks.status == TicketStatus::Closed {
            return self.existing_successor(tasks_ref).await;
        }

        let artifact =
            self.artifacts.find_by_ticket(tasks_ref).await?.ok_or_else(|| {
                laravel::abort_with(409, format!("{tasks_ref} has no artifact — nothing was executed"))
            })?;
        let todos: Vec<_> = self
            .todos
            .all()
            .await?
            .into_iter()
            .filter(|todo| todo.artifact_id == artifact.db_id)
            .collect();
        let actionable = todos
            .iter()
            .filter(|todo| todo.status != TodoStatus::RecordOnly)
            .count();
        let incomplete = todos
            .iter()
            .filter(|todo| todo.status != TodoStatus::Complete && todo.status != TodoStatus::RecordOnly)
            .count();
        if actionable == 0 || incomplete > 0 {
            self.events
                .record(
                    tasks_ref,
                    EventKind::StageActionRefused,
                    actor,
                    format!("auto-advance refused: {incomplete} actionable todo(s) not complete"),
                )
                .await?;
            return Err(laravel::abort_with(
                422,
                format!("auto-advance refused on {tasks_ref}: the Tasks ticket has no fully executed todo list"),
            ));
        }

        self.trigger_review(tasks_ref, Actor::Auto).await
    }

    /// Records the Review-stage decision (pipeline-orchestration R3):
    /// [`StageOutcome::Advance`] generates the Test ticket and closes the
    /// Review ticket; [`StageOutcome::Rework`] generates a new Tasks ticket
    /// carrying the review gaps — its todos carry lineage to the findings
    /// (artifacts-and-todos R7) — and closes the Review ticket. The deciding
    /// actor's channel is recorded on every event of the transition (R6: the
    /// UI and Overseer API paths are identical apart from the channel).
    /// Idempotent on retry.
    pub async fn record_review_outcome(
        &self,
        review_ref: &str,
        outcome: StageOutcome,
        actor: Actor,
    ) -> laravel::Result<TicketView> {
        let review = self.require_actionable(review_ref).await?;
        self.ensure_stage(&review, Stage::Review, "review outcome")?;
        if review.status == TicketStatus::Closed {
            return self.existing_successor(review_ref).await;
        }
        match outcome {
            StageOutcome::Advance => {
                self.generate_successor(&review, Stage::Test, TicketStatus::Pending, actor)
                    .await
            }
            StageOutcome::Rework { summary, findings } => {
                self.create_rework_ticket(&review, &summary, &findings, actor).await
            }
        }
    }

    /// Records the Test-stage decision (pipeline-orchestration R3):
    /// [`StageOutcome::Advance`] generates the Done ticket — born terminal
    /// (ticket-lifecycle R5) — and closes the Test ticket, closing the chain;
    /// [`StageOutcome::Rework`] generates a new Tasks ticket carrying the
    /// failed-test gaps with lineage to the failed-test findings (R7) and
    /// closes the Test ticket. Idempotent on retry.
    pub async fn record_test_outcome(
        &self,
        test_ref: &str,
        outcome: StageOutcome,
        actor: Actor,
    ) -> laravel::Result<TicketView> {
        let test = self.require_actionable(test_ref).await?;
        self.ensure_stage(&test, Stage::Test, "test outcome")?;
        if test.status == TicketStatus::Closed {
            return self.existing_successor(test_ref).await;
        }
        match outcome {
            StageOutcome::Advance => {
                self.generate_successor(&test, Stage::Done, TicketStatus::Done, actor)
                    .await
            }
            StageOutcome::Rework { summary, findings } => {
                self.create_rework_ticket(&test, &summary, &findings, actor).await
            }
        }
    }

    /// Restart via Brief (ticket-lifecycle R7): the Brief action on any
    /// non-terminal card generates a NEW Brief ticket seeded with everything
    /// learned across the existing chain — the caller's learnings plus a
    /// compiled inventory of every ticket reachable from the chain root
    /// (reference, stage, status) — while preserving ALL existing tickets and
    /// their history (nothing is closed, deleted, or modified). The new Brief
    /// is the root of a fresh chain (restart Briefs carry no origin edge;
    /// provenance lives in the seeded description — the chain edge kinds are
    /// exhausted and the domain stays untouched). Refused on Done tickets
    /// (terminal — no action is accepted on them) and inactive tickets.
    pub async fn restart_via_brief(
        &self,
        source_ref: &str,
        learnings: &str,
        actor: Actor,
    ) -> laravel::Result<TicketView> {
        let source = self.require_actionable(source_ref).await?;

        let graph = self.chains.graph().await?;
        let root = graph.origin(source_ref).unwrap_or_else(|| source_ref.to_string());
        let mut inventory = String::new();
        for reference in graph.traverse(&root) {
            if let Some(ticket) = self.tickets.find_by_reference(&reference).await? {
                inventory.push_str(&format!("- {reference} [{:?} {:?}]\n", ticket.stage, ticket.status));
            }
        }
        let seed =
            format!("{learnings}\n\nChain inventory at restart (source {source_ref}, chain root {root}):\n{inventory}");

        let brief = self
            .tickets
            .create(NewTicket {
                title: format!("Restart from {source_ref}"),
                description: seed,
                stage: Stage::Brief,
                tags: source.tags().to_vec(),
            })
            .await?;

        self.events
            .record(
                source_ref,
                EventKind::StageTriggered(Stage::Brief),
                actor,
                format!("brief restart triggered from {source_ref}"),
            )
            .await?;
        self.events
            .record(
                brief.reference(),
                EventKind::TicketCreated,
                actor,
                format!("restart Brief seeded with the learnings and chain of {source_ref}"),
            )
            .await?;
        Ok(brief)
    }

    /// Generates the Review ticket and closes the Tasks ticket
    /// (pipeline-orchestration R1). Driven by the auto-advance driver with
    /// [`Actor::Auto`]; the whole transition carries the triggering channel.
    async fn trigger_review(&self, tasks_ref: &str, actor: Actor) -> laravel::Result<TicketView> {
        let tasks = self.require_actionable(tasks_ref).await?;
        self.ensure_stage(&tasks, Stage::Tasks, "review trigger")?;
        self.generate_successor(&tasks, Stage::Review, TicketStatus::Pending, actor)
            .await
    }

    /// The core transition (pipeline-orchestration R1): generates
    /// `successor_stage` from `predecessor`, closes the predecessor, persists
    /// the chain edges (Generated predecessor→successor, ClosedBy
    /// successor→predecessor, Origin successor→chain root), and emits the
    /// trigger, creation, and closure events through the hub — all with the
    /// triggering actor's channel. The successor is born `born_status`
    /// (Pending; Done tickets are born terminal). Ticket content population
    /// is agent work (D5); the engine mints the placeholder title/description
    /// and seeds the successor's tags from the predecessor.
    async fn generate_successor(
        &self,
        predecessor: &TicketView,
        successor_stage: Stage,
        born_status: TicketStatus,
        actor: Actor,
    ) -> laravel::Result<TicketView> {
        if predecessor.status == TicketStatus::Closed {
            return Err(laravel::abort_with(
                409,
                format!("{} is already closed", predecessor.reference()),
            ));
        }
        let root = self.chain_root(predecessor.reference()).await?;
        let mut successor = self
            .tickets
            .create(NewTicket {
                title: format!("{successor_stage:?} ticket — {}", predecessor.reference()),
                description: format!(
                    "generated from {} by the {successor_stage:?} stage trigger",
                    predecessor.reference()
                ),
                stage: successor_stage,
                tags: predecessor.tags().to_vec(),
            })
            .await?;

        self.chains
            .link(EdgeKind::Generated, predecessor.reference(), successor.reference())
            .await?;
        self.chains
            .link(EdgeKind::ClosedBy, successor.reference(), predecessor.reference())
            .await?;
        self.chains.link(EdgeKind::Origin, successor.reference(), &root).await?;

        self.tickets
            .set_status(predecessor.reference(), TicketStatus::Closed)
            .await?;
        if born_status != TicketStatus::Pending {
            self.tickets.set_status(successor.reference(), born_status).await?;
            // Reload: the returned view must carry the born status (a Done
            // ticket is terminal on arrival, and callers check it).
            successor = self.require_ticket(successor.reference()).await?;
        }

        self.events
            .record(
                predecessor.reference(),
                EventKind::StageTriggered(successor_stage),
                actor,
                format!("{successor_stage:?} stage triggered"),
            )
            .await?;
        self.events
            .record(
                successor.reference(),
                EventKind::TicketCreated,
                actor,
                format!("{successor_stage:?} ticket generated from {}", predecessor.reference()),
            )
            .await?;
        self.events
            .record(
                predecessor.reference(),
                EventKind::TicketClosed,
                actor,
                format!(
                    "{} closed by the generation of {}",
                    predecessor.reference(),
                    successor.reference()
                ),
            )
            .await?;
        Ok(successor)
    }

    /// Rework transition (pipeline-orchestration R3; artifacts-and-todos R7):
    /// generates a new Tasks ticket carrying the findings that caused the
    /// rework. Every finding todo — a record-only todo on the source ticket
    /// (review gap / failed test) — gains a new todo on the rework ticket
    /// whose lineage points at the finding. The rework artifact is seeded
    /// with the rework summary through [`ArtifactService`] (append-only: the
    /// seed is version 1 and its append event goes through the hub). The
    /// source ticket is closed; the chain edges rejoin the cycle (chains are
    /// graphs — the domain's cycle-safe traversal applies). Events:
    /// `ReworkTicketCreated` + `TicketClosed`, with the deciding actor's
    /// channel. No `StageTriggered` event: the rework ticket is born ready
    /// for execution; its execution is triggered separately via
    /// [`PipelineEngine::start_execution`]. A rework WITHOUT findings is
    /// refused like every stage action — 422 + a `stage_action_refused`
    /// event on the source ticket; this single choke point covers BOTH the
    /// review- and test-outcome branches (close-e2e-flow-divergences D1).
    async fn create_rework_ticket(
        &self,
        source: &TicketView,
        summary: &str,
        findings: &[TodoId],
        actor: Actor,
    ) -> laravel::Result<TicketView> {
        if findings.is_empty() {
            // The refusal is audited on the SOURCE ticket before the 422 —
            // the gate + the precondition refusals log `stage_action_refused`
            // the same way; a rework outcome is an attempted stage action too
            // (close-e2e-flow-divergences D1 — the bare 422 is gone).
            self.events
                .record(
                    source.reference(),
                    EventKind::StageActionRefused,
                    actor,
                    "rework refused: requires at least one finding todo",
                )
                .await?;
            return Err(laravel::abort_with(
                422,
                "rework requires at least one finding todo — rework tickets must carry new todos",
            ));
        }
        for finding in findings {
            if self.todos.find_by_todo_id(finding.as_str()).await?.is_none() {
                return Err(laravel::abort_with(
                    404,
                    format!("finding todo {} does not exist", finding),
                ));
            }
        }

        let rework = self
            .tickets
            .create(NewTicket {
                title: format!("Rework — {}", source.title),
                description: summary.to_string(),
                stage: Stage::Tasks,
                tags: source.tags().to_vec(),
            })
            .await?;

        let artifact = self
            .artifact_service
            .append_version(rework.reference(), Stage::Tasks, summary, actor)
            .await?;

        for finding in findings {
            self.todos
                .create_with_lineage(artifact.db_id, Some(finding.as_str()))
                .await?;
        }

        let root = self.chain_root(source.reference()).await?;
        self.chains
            .link(EdgeKind::Generated, source.reference(), rework.reference())
            .await?;
        self.chains
            .link(EdgeKind::ClosedBy, rework.reference(), source.reference())
            .await?;
        self.chains.link(EdgeKind::Origin, rework.reference(), &root).await?;

        self.tickets
            .set_status(source.reference(), TicketStatus::Closed)
            .await?;

        self.events
            .record(
                rework.reference(),
                EventKind::ReworkTicketCreated,
                actor,
                format!(
                    "rework Tasks ticket created from {} carrying {} finding(s)",
                    source.reference(),
                    findings.len()
                ),
            )
            .await?;
        self.events
            .record(
                source.reference(),
                EventKind::TicketClosed,
                actor,
                format!("{} closed by rework ticket {}", source.reference(), rework.reference()),
            )
            .await?;
        Ok(rework)
    }

    /// Loads a ticket or 404s — the first step of every entry point.
    async fn require_ticket(&self, reference: &str) -> laravel::Result<TicketView> {
        self.tickets
            .find_by_reference(reference)
            .await?
            .ok_or_else(|| laravel::abort_with(404, format!("ticket {reference} does not exist")))
    }

    /// Loads a ticket that can accept actions: it must exist, not be terminal
    /// (Done — ticket-lifecycle R5: no further action is accepted on it), and
    /// not be inactive (soft-deleted — restore it first).
    async fn require_actionable(&self, reference: &str) -> laravel::Result<TicketView> {
        let ticket = self.require_ticket(reference).await?;
        if ticket.is_terminal() {
            return Err(laravel::abort_with(
                409,
                format!("ticket {reference} is Done — Done is terminal, no further action is accepted"),
            ));
        }
        if ticket.is_inactive() {
            return Err(laravel::abort_with(
                422,
                format!("ticket {reference} is inactive (soft-deleted); restore it before acting on it"),
            ));
        }
        Ok(ticket)
    }

    fn ensure_stage(&self, ticket: &TicketView, expected: Stage, action: &str) -> laravel::Result<()> {
        if ticket.stage != expected {
            return Err(laravel::abort_with(
                422,
                format!(
                    "{action} requires a {:?} ticket; {} is {:?}",
                    expected,
                    ticket.reference(),
                    ticket.stage
                ),
            ));
        }
        Ok(())
    }

    /// The chain-root Brief a generated ticket traces back to (design
    /// decision 5): the predecessor's recorded origin when it has one, the
    /// predecessor itself when it is a chain root (a Brief without an origin
    /// edge — including restart Briefs, which root fresh chains).
    async fn chain_root(&self, predecessor_ref: &str) -> laravel::Result<String> {
        let graph = self.chains.graph().await?;
        Ok(graph
            .origin(predecessor_ref)
            .unwrap_or_else(|| predecessor_ref.to_string()))
    }

    /// The successor a completed transition already generated — the
    /// idempotency path: a retry of a completed transition returns it without
    /// duplicating tickets, artifacts, or events. More than one recorded
    /// successor violates the engine's chain invariant (a closed ticket was
    /// closed by exactly one generation).
    async fn existing_successor(&self, reference: &str) -> laravel::Result<TicketView> {
        let graph = self.chains.graph().await?;
        let successors = graph.generated(reference);
        match successors.as_slice() {
            [only] => self
                .tickets
                .find_by_reference(only)
                .await?
                .ok_or_else(|| laravel::abort_with(409, format!("successor {only} is missing"))),
            [] => Err(laravel::abort_with(
                409,
                format!("{reference} is closed but no successor was recorded"),
            )),
            many => Err(laravel::abort_with(
                409,
                format!(
                    "{reference} has {} recorded successors — chain invariant violated",
                    many.len()
                ),
            )),
        }
    }
}
