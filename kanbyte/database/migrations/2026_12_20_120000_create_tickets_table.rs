use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("tickets", |table| {
            table.id();
            // Stable human-readable reference (design decision 6): unique across
            // all tickets, never changed once minted, persisted across the chain.
            table.string("reference").unique();
            table.string("title");
            table.text("description");
            table.enumeration("stage", ["brief", "spec", "tasks", "review", "test", "done"]);
            table
                .enumeration("status", ["pending", "green-lit", "in-progress", "closed", "done", "inactive"])
                .default("pending");
            table.json("tags").default("[]");
            table.timestamps();
        })
        .await
}