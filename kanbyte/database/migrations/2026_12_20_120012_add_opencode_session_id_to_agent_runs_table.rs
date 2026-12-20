use laravel::db::Transaction;

/// Additive OpenCode session-id column (agent-integration R7/R8; Phase
/// D-part-3b, task 4.5). FLAG: this is the ONLY schema change in D-part-3b.
///
/// Stall recovery (nudge) and message injection target the run's OpenCode
/// session, but the session id was never persisted — `agent_runs` stored the
/// session NAME only. The column is nullable and purely additive: runs created
/// before this change keep `None` (the supervisor treats a nudge-impossible
/// run by regenerating it), and no existing column, row, or index is modified.
/// Indexed because the supervisor resolves runs by their OpenCode session id
/// when surfacing session-side state.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("agent_runs", |table| {
            // The OpenCode session this run drives (opaque `ses_…` string from
            // the SessionDriver port). `None` for runs accepted before this
            // column existed.
            table.string("opencode_session_id").nullable();
            table.index(["opencode_session_id"]);
        })
        .await
}