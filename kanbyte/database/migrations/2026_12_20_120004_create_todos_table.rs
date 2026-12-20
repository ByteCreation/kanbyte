use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("todos", |table| {
            table.id();
            // Globally unique, never-reused todo id (design decision 6;
            // artifacts-and-todos R2). Minted at construction and guarded by the
            // unique index; because todos are never hard-deleted, a retired id's
            // row persists and the constraint blocks any reuse.
            table.string("todo_id").unique();
            table
                .enumeration("status", ["future", "in-progress", "complete", "paused", "record-only"])
                .default("future");
            table.string("assigned_agent").nullable();
            table.foreign_id("artifact_id").constrained();
            table.timestamps();
        })
        .await
}