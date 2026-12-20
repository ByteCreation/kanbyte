//! Stage prompt store (task 4.6; D6): DB-stored versioned stage prompts seeded
//! from the pinned `openspec/diagrams/Flow.drawio` (agent-integration R5).
//!
//! Prompts live in the `stage_prompts` table (unique `(stage, version)`); an
//! edit appends a new version and every subsequent run uses the latest one —
//! prior versions stay readable and are never overwritten. Every append is
//! logged through the event hub as exactly one `StagePromptVersionAppended`
//! event. Stage prompts belong to no ticket, so those events use
//! [`NO_TICKET_REFERENCE`].
//!
//! Seeding decision (documented per phase D brief): the six Flow.drawio lanes
//! map 1:1, in flow order, onto the six stages — lane N's action produces
//! stage N's ticket (lane 4 executes the Tasks ticket and generates the Review
//! ticket; lane 5 the Test ticket; lane 6 the Done ticket). Stage X therefore
//! seeds with the KanByte Agent cell of lane N, HTML-stripped from the pinned
//! XML; the only text fix is the span-split artifact "I terate" → "Iterate".
//! The diagram itself stays pinned and untouched — prompt edits happen through
//! [`StagePromptStore::append_version`], never by editing the diagram.

use crate::application::event_log::{EventLogService, NO_TICKET_REFERENCE};
use crate::domain::{Actor, EventKind, Stage};
use crate::infra::sqlite::stage_prompts::{StagePromptRepository, StagePromptView};

/// Version-1 stage prompt seeds extracted from the pinned `openspec/diagrams/Flow.drawio`
/// (see the module docs for the lane→stage mapping decision).
pub const FLOW_SEED_PROMPTS: [(Stage, &str); 6] = [
    (
        Stage::Brief,
        r#"Take the brief that was green lit by the human and populate the UI required fields such as title, unique reference, description, etc. Change the agent session name to have the reference and very short title. Interact with the KanByte API to generate the brief ticket. Unique reference created here will persist across the entire life of the ticket."#,
    ),
    (
        Stage::Spec,
        r#"Archive the BRIEF-REVIEWER agent spawned at the brief stage and close its tab in herdr. Spin up a new spec writer agent on default thinking (if available). Add this spec writer agent to herdr session just after this KanByte Agent. Give the spec writer agent the same session name as the KanByte agent but with the word SPEC-WRITER in caps after the reference and before the name. Spin up a new review agent on high thinking (if available). Add this review agent to herdr session just after the spec writer Agent. Give the review agent the same session name as the KanByte agent but with the word SPEC-REVIEWER in caps after the reference and before the name. KanByte agent then takes the brief and briefs the spec writer agent to generate an openspec entry for this task. The spec writer explains their spec to the review agent and the review agent will feedback and is responsible for green lighting the spec. Iterate between the spec writer and reviewer agents until reviewer agent signs off the spec, then the spec writer write the spec. The unique reference must be present so the spec can be identified when needed."#,
    ),
    (
        Stage::Tasks,
        r#"Archive the SPEC-WRITER and SPEC-REVIEWER agents spawned at the spec stage and close their tabs in herdr. Spin up a new builder agent on default thinking (if available). Add this builder agent to herdr session just after this KanByte Agent. Give the builder agent the same session name as the KanByte agent but with the word TASK-BUILDER in caps after the reference and before the name. Spin up a new review agent on high thinking (if available). Add this review agent to herdr session just after the builder Agent. Give the review agent the same session name as the KanByte agent but with the word TASK-REVIEWER in caps after the reference and before the name. KanByte agent then takes the brief and briefs the builder agent to task out the spec ready for execution. Each task is required for the UI of the task card and to keep track of progress. The builder explains their execution plan and tasks to the review agent and the review agent will feedback and is responsible for green lighting the tasks. Iterate between the builder and reviewer agents until reviewer agent signs off the tasks. The overall task must have the original unique reference so the tasks can be identified and paired with tickets and spec when needed. Each item on the todo list must also have a unique reference so each task to complete for this ticket can be tracked individually."#,
    ),
    (
        Stage::Review,
        r#"Archive the TASK-BUILDER and TASK-REVIEWER agents spawned at the spec stage and close their tabs in herdr. Spin up a new builder agent on default thinking (if available). Add this builder agent to herdr session just after this KanByte Agent. Give the builder agent the same session name as the KanByte agent but with the word TASK-EXECUTOR in caps after the reference and before the name. Spin up a new review agent on high thinking (if available). Add this review agent to herdr session just after the builder Agent. Give the review agent the same session name as the KanByte agent but with the word TASK-EXECUTOR-REVIEWER in caps after the reference and before the name. KanByte agent then takes the Tasks ticket todo items with all their unique IDs, and briefs the builder agent to execute. Each todo on the Tasks ticket is required for the UI of the task card to keep track of progress. As each item is done it must be ticked on the UI, when an item is in progress it must have the edit button UI. The builder explains their execution plan to the review agent and the review agent will feedback and is responsible for green lighting each todo item. Iterate between the builder and reviewer agents until reviewer agent signs off the tasks and executes them. This loop continues until all items on the todo list are complete. All UI elements such as descriptions need to be generated by the builder agent to make it clear a) what they are doing b) what step they are on c) what is happening. If any blockers are encountered it must be updated on the todo item on the UI (truncated to stop verbose text breaking the UI) and ask for a human to engage with the agent via OpenCode/Herdr to unblock."#,
    ),
    (
        Stage::Test,
        r#"Archive the TASK-EXECUTOR and TASK-EXECUTOR-REVIEWER agents spawned at the execute Tasks stage and close their tabs in herdr. Spin up a new builder agent on default thinking (if available). Add this builder agent to herdr session just after this KanByte Agent. Give the builder agent the same session name as the KanByte agent but with the word REVIEWER-BUILDER in caps after the reference and before the name. Spin up a new review agent on high thinking (if available). Add this review agent to herdr session just after the builder Agent. Give the review agent the same session name as the KanByte agent but with the word REVIEWER-REVIEWER in caps after the reference and before the name. KanByte agent then takes the original brief and summary of the actual task execution, and asks the REVIEWER-BUILDER to evaluate if the original brief has been completed by first explaining its plan to the reviewer and the reviewer feedback and gives the green light. If no: the KanByte agent needs to manage tickets. A Tasks ticket is created and the KanByte agent populates the UI required fields such as title, unique reference, todo items and their unique references, descriptions, etc. The original unique reference created at the brief stage will persist across the entire life of the ticket, as well as any todo item. There HAS to be new todo items recorded on the new Tasks ticket to address any issues or gaps discovered by the review. Done = a Tasks ticket with new actions is ready for execution. Once the Tasks ticket is created, the Review ticket can be closed. Archive the REVIEWER-BUILDER and REVIEWER-REVIEWER agents spawned at this stage and close their tabs in herdr. If yes: move onto next step."#,
    ),
    (
        Stage::Done,
        r#"Archive the REVIEWER-BUILDER and REVIEWER-REVIEWER agents spawned at the execute Tasks stage and close their tabs in herdr. Spin up a new builder agent on default thinking (if available). Add this builder agent to herdr session just after this KanByte Agent. Give the builder agent the same session name as the KanByte agent but with the word TEST-BUILDER in caps after the reference and before the name. Spin up a new review agent on high thinking (if available). Add this review agent to herdr session just after the builder Agent. Give the review agent the same session name as the KanByte agent but with the word TEST-REVIEWER in caps after the reference and before the name. KanByte agent then takes the test plan, and asks the TEST-BUILDER to execute by first explaining its test plan to the reviewer and the reviewer feedback and green lights. The TEST-BUILDER then updates the test ticket to have each test represented in the UI with todo ids, goes through all tests, and tick / cross off the UI if they pass /fail. If any test fails: the KanByte agent needs to manage tickets. A Tasks ticket is created and the KanByte agent populates the UI required fields such as title, unique reference, todo items and their unique references, descriptions, etc. The original unique reference created at the brief stage will persist across the entire life of the ticket, as well as any todo item that was added previously. There HAS to be new todo items recorded on the new Tasks ticket to address any issues or gaps discovered by the failed tests. Done = a Tasks ticket with new actions is ready for execution. Once the Tasks ticket is created, the Test ticket can be closed. Archive the TEST-BUILDER and TEST-REVIEWER agents spawned in this stage and close their tabs in herdr. If all tests pass: move onto next step."#,
    ),
];

#[derive(Clone, Copy, Debug, Default)]
pub struct StagePromptStore {
    prompts: StagePromptRepository,
    events: EventLogService,
}

impl StagePromptStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Seeds version 1 for every stage that has no prompt yet, from the pinned
    /// Flow.drawio seeds. Idempotent: stages that already have versions are
    /// left untouched. Returns how many stages were seeded.
    pub async fn seed_if_empty(&self) -> laravel::Result<usize> {
        let mut seeded = 0;
        for (stage, content) in FLOW_SEED_PROMPTS {
            if self.prompts.versions(stage).await?.is_empty() {
                self.append_version(stage, content, Actor::Auto).await?;
                seeded += 1;
            }
        }
        Ok(seeded)
    }

    /// The prompt version subsequent runs use: the latest one.
    pub async fn current(&self, stage: Stage) -> laravel::Result<Option<StagePromptView>> {
        self.prompts.latest(stage).await
    }

    /// All versions of a stage in append order, oldest first.
    pub async fn versions(&self, stage: Stage) -> laravel::Result<Vec<StagePromptView>> {
        self.prompts.versions(stage).await
    }

    /// Appends a new version for the stage (an edit) and logs it through the
    /// event hub. From here on, [`StagePromptStore::current`] returns the new
    /// version; prior versions stay readable (agent-integration R5).
    pub async fn append_version(&self, stage: Stage, content: &str, actor: Actor) -> laravel::Result<StagePromptView> {
        let view = self.prompts.append(stage, content).await?;
        self.events
            .record(
                NO_TICKET_REFERENCE,
                EventKind::StagePromptVersionAppended,
                actor,
                format!("{stage:?} prompt v{} appended", view.version),
            )
            .await?;
        Ok(view)
    }
}
