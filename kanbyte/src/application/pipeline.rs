//! Pipeline engine (single-ticket lifecycle): the core orchestrator over ONE
//! ticket that advances its stages IN PLACE (pipeline-orchestration;
//! ticket-lifecycle; artifacts-and-todos).
//!
//! The engine composes the Phase C repositories and the D-part-1 services:
//! every event is emitted through [`EventLogService::record`] (the hub —
//! nothing else writes events here), and rework/restart artifact seeds go
//! through [`ArtifactService`]. Every entry point takes an [`Actor`] so the
//! Web UI path (`HumanUi`) and the Overseer API path (`OverseerAgent`) wire
//! identical state changes; the event log records the channel.
//!
//! Mechanics:
//!
//! - **In-place stage advancement**: a stage trigger MOVES the ticket to the
//!   next stage on its one reference (`advance_stage`) — no successor ticket,
//!   no closed predecessor, no chain edges. The board card moves columns with
//!   it. Each advancement emits the `StageTriggered` event.
//! - **Status landing rule**: advancement lands the ticket `Pending` (Done
//!   lands `Done`) — *not* `InProgress`. `Go` (`start_execution`) remains the
//!   control that marks a Tasks/Review/Test ticket `InProgress` and fires the
//!   `StageTriggered` execution event; because advancement no longer
//!   pre-empts `InProgress`, the first Go after each stage boundary is never
//!   swallowed by the already-InProgress no-op.
//! - **Green-light gate**: spec generation requires the human green-light
//!   event on the Brief-stage ticket; without it the action is refused and a
//!   [`EventKind::StageActionRefused`] event is logged. Gated stops are never
//!   auto-recovered: every attempt is explicit, and only the gate event
//!   releases progression.
//! - **Rework cycles**: a review outcome SHALL either advance the ticket to
//!   the Test stage OR step it back to Tasks carrying the review gaps; a test
//!   outcome SHALL either advance it to Done OR step it back to Tasks
//!   carrying the failed-test gaps. A stepped-back ticket re-runs the FULL
//!   forward path (Tasks→Review→Test) — a test failure does not skip Review.
//!   Rework todos carry lineage to the findings. Progression is never assumed
//!   linear.
//! - **Ungated auto-advance**: when the Tasks stage completes — all
//!   actionable todos `Complete`, the engine-observable completion — the
//!   Review action is auto-triggered with actor `auto` on the SAME ticket
//!   (`StageTriggered(Review)` + [`Actor::Auto`]), continuing until the next
//!   gate or terminal state. Review/Test completion is outcome-driven (an
//!   external decision signal, not engine-observable state), so those
//!   transitions are explicit entry points carrying the caller's actor
//!   channel — auto-advancing them would erase the deciding actor's channel.
//!   After the auto-triggered advancement the engine stops: its completion
//!   awaits [`PipelineEngine::record_review_outcome`].
//! - **Done terminal**: a ticket that reaches the Done stage is terminal; no
//!   further action is accepted on it (plain 409 errors) and all of its data
//!   stays queryable. There is no separate "Done ticket" — Done is the final
//!   stage of the one ticket.
//! - **Idempotent transitions**: a retry of a completed forward transition is
//!   a no-op that returns the ticket unchanged (stage-position check — the
//!   ticket is already at or past the stage the trigger would move it to).
//!   Refused attempts (gate or precondition) log one refusal event per
//!   attempt and never change state.
//! - **Restart via Brief**: the Brief action on any non-terminal ticket RESETS
//!   the same ticket to the Brief stage (status `Pending`), preserving its
//!   full history (events + versioned artifacts) and appending a fresh Brief
//!   artifact version seeded with the learnings. No new ticket is created —
//!   everything learned is already on the ticket.

use crate::application::artifacts::ArtifactService;
use crate::application::event_log::EventLogService;
use crate::domain::{Actor, EventKind, Stage, Ticket as TicketTrait, TicketStatus, TodoId, TodoStatus};
use crate::infra::sqlite::artifacts::ArtifactRepository;
use crate::infra::sqlite::tickets::{NewTicket, TicketRepository, TicketView};
use crate::infra::sqlite::todos::TodoRepository;

/// The outcome of a Review/Test-stage decision (pipeline-orchestration).
#[derive(Clone, Debug, PartialEq)]
pub enum StageOutcome {
    /// The stage passed: advance the ticket to the next stage — Test for
    /// Review, Done (terminal) for Test.
    Advance,
    /// The stage found gaps: step the ticket BACK to Tasks. `summary` seeds
    /// the ticket's Tasks artifact (a fresh version); `findings` are the
    /// finding todos (review gaps / failed tests, record-only per
    /// artifacts-and-todos) that caused the rework — each gains a new todo on
    /// the stepped-back ticket carrying lineage to the finding. At least one
    /// finding is required: a stepped-back ticket MUST carry new todos.
    Rework { summary: String, findings: Vec<TodoId> },
}

/// The pipeline engine: in-place stage advancement, the green-light gate,
/// rework step-backs, ungated auto-advance, the Done terminal, and the
/// Brief-restart reset. State changes go through the Phase C repositories;
/// events go exclusively through [`EventLogService`].
#[derive(Clone, Copy, Debug, Default)]
pub struct PipelineEngine {
    tickets: TicketRepository,
    todos: TodoRepository,
    artifacts: ArtifactRepository,
    artifact_service: ArtifactService,
    events: EventLogService,
}

impl PipelineEngine {
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates the opening Brief ticket — the one ticket's first stage. Both
    /// channels can call it; the creation event records the actor channel. The
    /// engine mints the stable reference (which never changes across the
    /// ticket's lifecycle); title/description/tags are populated by the caller
    /// (agent or API consumer).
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

    /// The human green-light gate (pipeline-orchestration): records the
    /// explicit green-light event and makes the Brief-stage ticket eligible
    /// for spec generation — still on the same reference. The Web UI Green
    /// Light control passes [`Actor::HumanUi`]; the event log records the
    /// channel. Idempotent: a retry on an already-green-lit ticket is a no-op
    /// that never duplicates the gate event.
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

    /// Create Spec trigger (pipeline-orchestration): moves the ticket to the
    /// Spec stage IN PLACE, emitting the stage-triggered event through the
    /// hub — no successor ticket, no closed predecessor. GATED: the
    /// Brief-stage ticket must carry the human green light — without it the
    /// action is refused and a [`EventKind::StageActionRefused`] event is
    /// logged. Gated stops are never auto-recovered: this entry point is only
    /// ever called explicitly. Idempotent: a retry once the ticket already
    /// stands at (or past) the Spec stage returns the ticket unchanged.
    pub async fn create_spec(&self, brief_ref: &str, actor: Actor) -> laravel::Result<TicketView> {
        let brief = self.require_actionable(brief_ref).await?;
        if self.already_at_or_past(&brief, Stage::Spec) {
            return Ok(brief);
        }
        self.ensure_stage(&brief, Stage::Brief, "create spec")?;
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
        self.advance_stage(&brief, Stage::Spec, actor).await
    }

    /// Create Tasks trigger (ungated — the gate set is the human green light
    /// and the terminal Done state only): moves the ticket to the Tasks stage
    /// in place. Idempotent on retry (stage-position check).
    pub async fn create_tasks(&self, spec_ref: &str, actor: Actor) -> laravel::Result<TicketView> {
        let spec = self.require_actionable(spec_ref).await?;
        if self.already_at_or_past(&spec, Stage::Tasks) {
            return Ok(spec);
        }
        self.ensure_stage(&spec, Stage::Spec, "create tasks")?;
        self.advance_stage(&spec, Stage::Tasks, actor).await
    }

    /// Starts a stage's execution (the Go control): marks the ticket
    /// `InProgress` while its stage's execution runs and fires the
    /// `StageTriggered` execution event on it. The execution phases are
    /// Tasks, Review, and Test. Idempotent: Go while already InProgress is a
    /// no-op that never duplicates the trigger event.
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

    /// Auto-advance driver (pipeline-orchestration): reports that the
    /// Tasks-stage execution is complete. The engine verifies every actionable
    /// todo on the ticket's Tasks artifact is `Complete` (record-only todos
    /// are findings/notes, display-only — artifacts-and-todos — and never
    /// block or count), then AUTO-triggers the Review action with actor
    /// `auto` ON THE SAME TICKET: the trigger event is
    /// `StageTriggered(Review)` with [`Actor::Auto`], and the whole
    /// auto-triggered transition carries the auto channel. `actor` is the
    /// channel reporting the completion; it is recorded on the refusal event
    /// when the precondition is not met.
    ///
    /// Auto-advance continues until the next gate or terminal state: after
    /// the ticket advances to Review the engine stops, because Review
    /// completion is an outcome decision ([`PipelineEngine::record_review_outcome`]),
    /// not engine-observable state. Idempotent on retry (stage-position
    /// check).
    pub async fn on_tasks_execution_complete(&self, tasks_ref: &str, actor: Actor) -> laravel::Result<TicketView> {
        let tasks = self.require_actionable(tasks_ref).await?;
        if self.already_at_or_past(&tasks, Stage::Review) {
            return Ok(tasks);
        }
        self.ensure_stage(&tasks, Stage::Tasks, "tasks execution completion")?;

        let artifact = self
            .artifacts
            .find_by_ticket_and_stage(tasks_ref, Stage::Tasks)
            .await?
            .ok_or_else(|| {
                laravel::abort_with(409, format!("{tasks_ref} has no Tasks artifact — nothing was executed"))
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
                format!("auto-advance refused on {tasks_ref}: the Tasks stage has no fully executed todo list"),
            ));
        }

        self.trigger_review(tasks_ref, Actor::Auto).await
    }

    /// Records the Review-stage decision (pipeline-orchestration):
    /// [`StageOutcome::Advance`] moves the ticket to the Test stage in place;
    /// [`StageOutcome::Rework`] steps the ticket BACK to Tasks carrying the
    /// review gaps — its todos carry lineage to the findings (artifacts-and-
    /// todos) — on the same reference. The deciding actor's channel is
    /// recorded on every event of the transition. Idempotent on retry once
    /// the ticket already stands at (or past) the Test stage.
    pub async fn record_review_outcome(
        &self,
        review_ref: &str,
        outcome: StageOutcome,
        actor: Actor,
    ) -> laravel::Result<TicketView> {
        let review = self.require_actionable(review_ref).await?;
        if self.already_at_or_past(&review, Stage::Test) {
            return Ok(review);
        }
        self.ensure_stage(&review, Stage::Review, "review outcome")?;
        match outcome {
            StageOutcome::Advance => self.advance_stage(&review, Stage::Test, actor).await,
            StageOutcome::Rework { summary, findings } => {
                self.step_back_to_tasks(&review, &summary, &findings, actor).await
            }
        }
    }

    /// Records the Test-stage decision (pipeline-orchestration):
    /// [`StageOutcome::Advance`] moves the ticket to the Done stage — born
    /// terminal (ticket-lifecycle: Done is terminal and preserved), there is
    /// no separate "Done ticket"; [`StageOutcome::Rework`] steps the ticket
    /// BACK to Tasks carrying the failed-test gaps with lineage to the
    /// failed-test findings, on the same reference. A stepped-back ticket
    /// re-runs the full forward path — a test failure does not skip Review.
    /// Idempotent on retry: a Done ticket is terminal (409 — no further
    /// action is accepted on it).
    pub async fn record_test_outcome(
        &self,
        test_ref: &str,
        outcome: StageOutcome,
        actor: Actor,
    ) -> laravel::Result<TicketView> {
        let test = self.require_actionable(test_ref).await?;
        self.ensure_stage(&test, Stage::Test, "test outcome")?;
        match outcome {
            StageOutcome::Advance => self.advance_stage(&test, Stage::Done, actor).await,
            StageOutcome::Rework { summary, findings } => {
                self.step_back_to_tasks(&test, &summary, &findings, actor).await
            }
        }
    }

    /// Restart via Brief (ticket-lifecycle): the Brief action on any
    /// non-terminal ticket RESETS the SAME ticket to the Brief stage (status
    /// `Pending`), preserving its full history — the event log and every
    /// versioned artifact stay intact — and appending a FRESH Brief artifact
    /// version seeded with the learnings. No new ticket is created: everything
    /// learned is already on the ticket. Refused on Done tickets (terminal —
    /// no action is accepted on them) and inactive tickets.
    pub async fn restart_via_brief(
        &self,
        source_ref: &str,
        learnings: &str,
        actor: Actor,
    ) -> laravel::Result<TicketView> {
        let source = self.require_actionable(source_ref).await?;

        self.tickets.set_stage(source_ref, Stage::Brief).await?;
        if source.status != TicketStatus::Pending {
            self.tickets.set_status(source_ref, TicketStatus::Pending).await?;
        }

        // The fresh Brief artifact version: the reset appends (append-only —
        // the original versions stay readable), seeded with the learnings.
        self.artifact_service
            .append_version(source_ref, Stage::Brief, learnings, actor)
            .await?;

        self.events
            .record(
                source_ref,
                EventKind::StageTriggered(Stage::Brief),
                actor,
                format!("brief restart triggered — {source_ref} reset to the Brief stage, history preserved"),
            )
            .await?;
        self.require_ticket(source_ref).await
    }

    /// Generates the Review advancement ON THE SAME TICKET
    /// (pipeline-orchestration). Driven by the auto-advance driver with
    /// [`Actor::Auto`]; the whole transition carries the triggering channel.
    async fn trigger_review(&self, tasks_ref: &str, actor: Actor) -> laravel::Result<TicketView> {
        let tasks = self.require_actionable(tasks_ref).await?;
        self.ensure_stage(&tasks, Stage::Tasks, "review trigger")?;
        self.advance_stage(&tasks, Stage::Review, actor).await
    }

    /// The core transition (pipeline-orchestration): moves the ticket to
    /// `next_stage` IN PLACE on its one reference — no successor ticket, no
    /// close, no chain edges — and emits the stage-triggered event through
    /// the hub with the triggering actor's channel.
    ///
    /// **Status landing rule**: advancement lands the ticket `Pending` (Done
    /// lands `Done`) — never `InProgress`. `Go` (`start_execution`) remains
    /// the control that marks a stage's execution started and fires the
    /// execution event; because advancement no longer pre-empts `InProgress`,
    /// the first Go after each stage boundary is never swallowed by the
    /// already-InProgress no-op. The reload returns the landed view (a Done
    /// ticket is terminal on arrival, and callers check it).
    async fn advance_stage(&self, ticket: &TicketView, next_stage: Stage, actor: Actor) -> laravel::Result<TicketView> {
        let reference = ticket.reference();
        self.tickets.set_stage(reference, next_stage).await?;

        let landed = if next_stage == Stage::Done {
            TicketStatus::Done
        } else {
            TicketStatus::Pending
        };
        if ticket.status != landed {
            self.tickets.set_status(reference, landed).await?;
        }

        self.events
            .record(
                reference,
                EventKind::StageTriggered(next_stage),
                actor,
                format!("{next_stage:?} stage triggered — ticket advanced in place"),
            )
            .await?;
        self.require_ticket(reference).await
    }

    /// Rework transition (pipeline-orchestration; artifacts-and-todos): steps
    /// the ticket BACK to Tasks on its one reference — no rework ticket is
    /// minted — carrying the findings that caused the rework. Every finding
    /// todo — a record-only todo on the ticket (review gap / failed test) —
    /// gains a new todo on the ticket's Tasks artifact whose lineage points at
    /// the finding. The rework summary is appended as a fresh version of the
    /// ticket's Tasks artifact through [`ArtifactService`] (append-only: prior
    /// versions stay readable, and the append event goes through the hub).
    /// The ticket lands `InProgress` (the rework decision authorizes the
    /// re-entry execution; the Tasks execute roster respawns via the Go
    /// trigger's liveness-aware guard). Events: the deciding actor's channel
    /// is recorded on the transition's `StageTriggered(Tasks)` event. A rework
    /// WITHOUT findings is refused like every stage action — 422 + a
    /// `stage_action_refused` event on the ticket; this single choke point
    /// covers BOTH the review- and test-outcome branches.
    async fn step_back_to_tasks(
        &self,
        source: &TicketView,
        summary: &str,
        findings: &[TodoId],
        actor: Actor,
    ) -> laravel::Result<TicketView> {
        if findings.is_empty() {
            // The refusal is audited on the ticket before the 422 — the gate +
            // the precondition refusals log `stage_action_refused` the same
            // way; a rework outcome is an attempted stage action too.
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
                "rework requires at least one finding todo — a stepped-back ticket must carry new todos",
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

        self.tickets.set_stage(source.reference(), Stage::Tasks).await?;
        self.tickets
            .set_status(source.reference(), TicketStatus::InProgress)
            .await?;

        let artifact = self
            .artifact_service
            .append_version(source.reference(), Stage::Tasks, summary, actor)
            .await?;

        for finding in findings {
            self.todos
                .create_with_lineage(artifact.db_id, Some(finding.as_str()))
                .await?;
        }

        self.events
            .record(
                source.reference(),
                EventKind::StageTriggered(Stage::Tasks),
                actor,
                format!("rework: stepped back to Tasks carrying {} finding(s)", findings.len()),
            )
            .await?;
        self.require_ticket(source.reference()).await
    }

    /// Loads a ticket or 404s — the first step of every entry point.
    async fn require_ticket(&self, reference: &str) -> laravel::Result<TicketView> {
        self.tickets
            .find_by_reference(reference)
            .await?
            .ok_or_else(|| laravel::abort_with(404, format!("ticket {reference} does not exist")))
    }

    /// Loads a ticket that can accept actions: it must exist, not be terminal
    /// (Done — no further action is accepted on it), and not be inactive
    /// (soft-deleted — restore it first).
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

    /// The stage-position idempotency check: has the ticket ALREADY ADVANCED
    /// to (or past) `stage`? A retry of a completed forward transition is a
    /// no-op that returns the ticket without duplicating the transition,
    /// events, or artifacts (the single-ticket flip of the chain model's
    /// "successor already exists?" guard).
    fn already_at_or_past(&self, ticket: &TicketView, stage: Stage) -> bool {
        stage_rank(ticket.stage) >= stage_rank(stage)
    }
}

/// The board-column order as a rank (Brief→Spec→Tasks→Review→Test→Done) — the
/// stage-position vocabulary the idempotency check compares against.
fn stage_rank(stage: Stage) -> u8 {
    match stage {
        Stage::Brief => 0,
        Stage::Spec => 1,
        Stage::Tasks => 2,
        Stage::Review => 3,
        Stage::Test => 4,
        Stage::Done => 5,
    }
}
