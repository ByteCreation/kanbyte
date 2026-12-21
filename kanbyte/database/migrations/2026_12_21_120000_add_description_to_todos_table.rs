use laravel::db::Transaction;

/// Additive todo description column (add-todo-creation D1): the per-item
/// content the flow requires — the builder-generated task text the Tasks
/// stage populates, and where a blocker note can live ("blockers … updated
/// on the todo item").
///
/// Nullable because a todo can be minted and refined; the card renders
/// whatever is present. Purely additive — no existing column, row, or index
/// is modified. The description is the todo's OWN content, not an artifact
/// version: a blocker update must never fork the artifact version (D1).
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("todos", |table| {
            table.string("description").nullable();
        })
        .await
}