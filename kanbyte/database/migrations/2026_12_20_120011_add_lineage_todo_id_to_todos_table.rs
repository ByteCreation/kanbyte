use laravel::db::Transaction;

/// Additive rework-lineage column (artifacts-and-todos R7; Phase D-part-2,
/// task 4.2). FLAG: this is the ONLY schema change in Phase D-part-2.
///
/// Existing structures could not express todo→finding lineage:
/// - todo→todo dependency edges are same-ticket-only (the dependency
///   resolver rejects cross-ticket edges), while findings live on the source
///   ticket and rework todos on the NEW rework ticket;
/// - dependency edges carry gating semantics — a record-only finding can
///   never become `Complete`, so a rework todo gated on it would deadlock;
/// - the todos table carried no lineage field.
///
/// The column is nullable and purely additive — no existing column, row, or
/// index is modified. It is keyed on the never-reused `todos.todo_id` string
/// (design decision 6) rather than the row id: todos are never hard-deleted,
/// so a lineage reference stays valid forever (the same convention as
/// `ticket_edges` keying on references).
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("todos", |table| {
            // Rework lineage: the id of the record-only finding todo (review
            // gap / failed test) that caused this todo's rework ticket to
            // exist. `None` for todos carrying no rework lineage.
            table.string("lineage_todo_id").nullable();
            table.index(["lineage_todo_id"]);
        })
        .await
}