use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("artifacts", |table| {
            table.id();
            // Each stage ticket owns exactly one artifact (artifacts-and-todos R1).
            table.string("ticket_reference").unique();
            table.enumeration("stage", ["brief", "spec", "tasks", "review", "test", "done"]);
            table.timestamps();
        })
        .await
}