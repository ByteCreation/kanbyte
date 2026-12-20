use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("dependencies", |table| {
            table.id();
            // First-class dependency edges (artifacts-and-todos R5): a blocked
            // todo waits on a prerequisite that is either another todo or a
            // ticket (by reference). Exactly one target column is populated.
            table.string("blocked_todo_id");
            table.enumeration("target_kind", ["todo", "ticket"]);
            table.string("target_todo_id").nullable();
            table.string("target_ticket_reference").nullable();
            table.timestamps();

            table.unique(["blocked_todo_id", "target_kind", "target_todo_id", "target_ticket_reference"]);
            table.index(["blocked_todo_id"]);
            table.index(["target_todo_id"]);
            table.index(["target_ticket_reference"]);
        })
        .await
}