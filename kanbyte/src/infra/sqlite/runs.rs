//! Agent-run persistence: [`AgentRunView`] implements `domain::AgentRun` over
//! rows in the `agent_runs` table; [`AgentRunRepository`] is the async
//! write/read path.
//!
//! Thinking semantics (agent-integration R2): `thinking` is the level the run
//! actually executed; `fallback_requested` is set iff a fallback was recorded,
//! in which case the pair `(requested, actual)` reconstructs the domain
//! `ThinkingFallback`. `last_heartbeat_at` (wall clock, Phase D5 sweep) sits
//! beside the domain's heartbeat counter.

use laravel::model::{create, update};
use laravel::time::Timestamp;

use crate::domain::{self, HerdrTabId, ThinkingFallback};
use crate::infra::sqlite::mapping;
use crate::models::AgentRun as AgentRunModel;

/// In-memory view of an agent-run row; implements `domain::AgentRun`.
#[derive(Clone, Debug)]
pub struct AgentRunView {
    pub db_id: i64,
    pub ticket_reference: String,
    pub role: Option<domain::SubAgentRole>,
    pub session_name: String,
    /// The OpenCode session id this run drives (agent-integration R7/R8:
    /// nudges and injection target it). `None` for pre-D-part-3b runs.
    pub opencode_session_id: Option<String>,
    pub status: domain::RunStatus,
    pub error: Option<String>,
    pub thinking: domain::ThinkingLevel,
    pub fallback: Option<ThinkingFallback>,
    pub signoff_iterations: u32,
    pub heartbeat_count: u32,
    pub herdr_tab: Option<HerdrTabId>,
    /// Wall-clock liveness for the Phase D5 supervisor sweep (not on the
    /// domain trait).
    pub last_heartbeat_at: Option<Timestamp>,
    /// Row creation time: the liveness reference for runs that never
    /// heartbeated (the sweep measures their silence from creation).
    pub created_at: Timestamp,
}

impl domain::AgentRun for AgentRunView {
    fn run_id(&self) -> u64 {
        self.db_id as u64
    }

    fn ticket_reference(&self) -> &str {
        &self.ticket_reference
    }

    fn role(&self) -> Option<domain::SubAgentRole> {
        self.role
    }

    fn session_name(&self) -> &str {
        &self.session_name
    }

    fn status(&self) -> domain::RunStatus {
        self.status
    }

    fn set_status(&mut self, status: domain::RunStatus) {
        self.status = status;
    }

    fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    fn record_error(&mut self, error: &str) {
        self.error = Some(error.to_string());
    }

    fn thinking(&self) -> domain::ThinkingLevel {
        self.thinking
    }

    fn thinking_fallback(&self) -> Option<ThinkingFallback> {
        self.fallback
    }

    fn record_thinking_fallback(&mut self, fallback: ThinkingFallback) {
        // The fallback's `actual` level is the level the run executed, so it
        // becomes `thinking` — matching the persisted semantics.
        self.fallback = Some(fallback);
        self.thinking = fallback.actual;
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

fn from_model(row: &AgentRunModel) -> AgentRunView {
    let fallback = row.fallback_requested.map(|requested| ThinkingFallback {
        requested: mapping::thinking_from_db(requested),
        actual: mapping::thinking_from_db(row.thinking),
    });
    AgentRunView {
        db_id: row.id,
        ticket_reference: row.ticket_reference.clone(),
        role: row.role.map(mapping::role_from_db),
        session_name: row.session_name.clone(),
        opencode_session_id: row.opencode_session_id.clone(),
        status: mapping::run_status_from_db(row.status),
        error: row.error.clone(),
        thinking: mapping::thinking_from_db(row.thinking),
        fallback,
        signoff_iterations: row.signoff_iterations as u32,
        heartbeat_count: row.heartbeat_count as u32,
        herdr_tab: row.herdr_tab_id.map(|id| HerdrTabId::new(id as u64)),
        last_heartbeat_at: row.last_heartbeat_at,
        created_at: row.created_at,
    }
}

/// Input for [`AgentRunRepository::create`].
#[derive(Clone, Debug)]
pub struct NewAgentRun {
    pub ticket_reference: String,
    pub role: Option<domain::SubAgentRole>,
    pub session_name: String,
    /// The OpenCode session id this run drives, when known at creation
    /// (acceptance / roster spawn wire it; agent-integration R7/R8).
    pub opencode_session_id: Option<String>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct AgentRunRepository;

impl AgentRunRepository {
    pub async fn create(&self, input: NewAgentRun) -> laravel::Result<AgentRunView> {
        let row = create!(AgentRunModel {
            ticket_reference: input.ticket_reference.clone(),
            role: input.role.map(mapping::role_to_db),
            session_name: input.session_name.clone(),
            opencode_session_id: input.opencode_session_id.clone(),
        })
        .await?;
        Ok(from_model(&row))
    }

    pub async fn find(&self, db_id: i64) -> laravel::Result<Option<AgentRunView>> {
        Ok(AgentRunModel::find(db_id).await?.as_ref().map(from_model))
    }

    /// All runs for a ticket in spawn order — the owning agent's run first
    /// (lowest id), then roster sub-agent runs.
    pub async fn for_ticket(&self, ticket_reference: &str) -> laravel::Result<Vec<AgentRunView>> {
        let rows = AgentRunModel::query()
            .filter(AgentRunModel::ticket_reference.eq(ticket_reference))
            .order_by(AgentRunModel::id)
            .get()
            .await?;
        Ok(rows.iter().map(from_model).collect())
    }

    /// Every run in spawn order — the board page's ONE fetch of run summaries
    /// (add-session-recovery D6: the per-card launch menu's run list rides a
    /// single list prop, the registry-icon-map pattern — no per-card query).
    /// Additive.
    pub async fn all(&self) -> laravel::Result<Vec<AgentRunView>> {
        let rows = AgentRunModel::query().order_by(AgentRunModel::id).get().await?;
        Ok(rows.iter().map(from_model).collect())
    }

    pub async fn set_status(&self, db_id: i64, status: domain::RunStatus) -> laravel::Result<AgentRunView> {
        let mut row = AgentRunModel::find_or_fail(db_id).await?;
        update!(row {
            status: mapping::run_status_to_db(status)
        })
        .await?;
        Ok(from_model(&row))
    }

    pub async fn record_error(&self, db_id: i64, error: &str) -> laravel::Result<AgentRunView> {
        let mut row = AgentRunModel::find_or_fail(db_id).await?;
        update!(row {
            error: Some(error.to_string())
        })
        .await?;
        Ok(from_model(&row))
    }

    /// Records a thinking-level fallback: the requested level plus the level
    /// actually run (agent-integration R2).
    pub async fn record_thinking_fallback(
        &self,
        db_id: i64,
        fallback: ThinkingFallback,
    ) -> laravel::Result<AgentRunView> {
        let mut row = AgentRunModel::find_or_fail(db_id).await?;
        update!(row {
            thinking: mapping::thinking_to_db(fallback.actual),
            fallback_requested: Some(mapping::thinking_to_db(fallback.requested)),
        })
        .await?;
        Ok(from_model(&row))
    }

    /// Sets the thinking level the run executes (agent-integration R2). Needed
    /// when a reviewer spawns on high thinking WITHOUT a fallback — the
    /// fallback recorder above only covers the unavailable-high path. FLAG
    /// B-3a: additive extension of the Phase C repository.
    pub async fn set_thinking(&self, db_id: i64, level: domain::ThinkingLevel) -> laravel::Result<AgentRunView> {
        let mut row = AgentRunModel::find_or_fail(db_id).await?;
        update!(row {
            thinking: mapping::thinking_to_db(level)
        })
        .await?;
        Ok(from_model(&row))
    }

    pub async fn record_signoff_iteration(&self, db_id: i64) -> laravel::Result<AgentRunView> {
        let mut row = AgentRunModel::find_or_fail(db_id).await?;
        update!(row {
            signoff_iterations: row.signoff_iterations + 1
        })
        .await?;
        Ok(from_model(&row))
    }

    /// Counts a heartbeat: bumps the counter and stamps wall-clock liveness
    /// for the Phase D5 sweep.
    pub async fn record_heartbeat(&self, db_id: i64) -> laravel::Result<AgentRunView> {
        let mut row = AgentRunModel::find_or_fail(db_id).await?;
        update!(row {
            heartbeat_count: row.heartbeat_count + 1,
            last_heartbeat_at: Some(Timestamp::from(laravel::now())),
        })
        .await?;
        Ok(from_model(&row))
    }

    pub async fn attach_herdr_tab(&self, db_id: i64, tab: HerdrTabId) -> laravel::Result<AgentRunView> {
        let mut row = AgentRunModel::find_or_fail(db_id).await?;
        update!(row {
            herdr_tab_id: Some(tab.as_u64() as i64)
        })
        .await?;
        Ok(from_model(&row))
    }

    pub async fn clear_herdr_tab(&self, db_id: i64) -> laravel::Result<AgentRunView> {
        let mut row = AgentRunModel::find_or_fail(db_id).await?;
        update!(row { herdr_tab_id: None }).await?;
        Ok(from_model(&row))
    }

    /// All runs in the given status, in spawn order. The supervisor sweep's
    /// stall state is queryable through it (the card stall badge and the
    /// recovery pass both read `Stalled` runs here). FLAG B-3b: additive.
    pub async fn by_status(&self, status: domain::RunStatus) -> laravel::Result<Vec<AgentRunView>> {
        let rows = AgentRunModel::query()
            .filter(AgentRunModel::status.eq(mapping::run_status_to_db(status)))
            .order_by(AgentRunModel::id)
            .get()
            .await?;
        Ok(rows.iter().map(from_model).collect())
    }

    /// The supervisor sweep's silence scan (agent-integration R6): ACTIVE runs
    /// whose liveness reference — `last_heartbeat_at`, falling back to
    /// `created_at` for runs that never heartbeated — is strictly older than
    /// `before`. Policy-free: the service computes the cutoff from its
    /// configured heartbeat timeout and injects `now`, so tests simulate
    /// silence without sleeping. Paused runs are excluded by the status
    /// filter (a paused run is not silent-by-failure). FLAG B-3b: additive.
    pub async fn silent_active_runs(&self, before: Timestamp) -> laravel::Result<Vec<AgentRunView>> {
        let rows = AgentRunModel::query()
            .filter(AgentRunModel::status.eq(mapping::run_status_to_db(domain::RunStatus::Active)))
            .get()
            .await?;
        Ok(rows
            .iter()
            .filter(|row| row.last_heartbeat_at.unwrap_or(row.created_at) < before)
            .map(from_model)
            .collect())
    }

    /// Stamps wall-clock liveness WITHOUT counting a heartbeat. The resume path
    /// uses it to open a fresh silence window, so a resumed run is not instantly
    /// re-stalled by a stale heartbeat; the counter stays the count of agent
    /// heartbeats. FLAG B-3b: additive.
    pub async fn stamp_liveness(&self, db_id: i64) -> laravel::Result<AgentRunView> {
        let mut row = AgentRunModel::find_or_fail(db_id).await?;
        update!(row {
            last_heartbeat_at: Some(Timestamp::from(laravel::now())),
        })
        .await?;
        Ok(from_model(&row))
    }
}
