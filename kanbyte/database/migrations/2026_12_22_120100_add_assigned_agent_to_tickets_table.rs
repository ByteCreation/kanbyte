use laravel::db::Transaction;

/// The ticket-level agent assignment (add-agent-registry D3): the optional
/// assigned-agent name on a ticket, set through
/// `POST /api/tickets/{reference}/assign-agent`. Nullable — an unassigned
/// ticket resolves its spawn pin through `agent.default_assigned` → the
/// global `opencode_model` → the server default, exactly as before.
///
/// No FK constraint to `agents.name` (D3): registry names may be removed
/// later, and an assignment naming a removed agent degrades to the documented
/// fallback (avatar + pin lookups simply find nothing) rather than blocking
/// the removal or the ticket. Purely additive — no existing column, row, or
/// index is modified.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("tickets", |table| {
            table.string("assigned_agent").nullable();
        })
        .await
}