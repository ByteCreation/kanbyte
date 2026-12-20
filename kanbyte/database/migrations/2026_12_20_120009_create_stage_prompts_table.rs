use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("stage_prompts", |table| {
            table.id();
            // DB-stored versioned stage prompts (agent-integration R5; task 4.6).
            // Each edit appends a new version; the unique index makes the version
            // sequence per stage collision-safe.
            table.enumeration("stage", ["brief", "spec", "tasks", "review", "test", "done"]);
            table.integer("version");
            table.text("content");
            table.timestamps();

            table.unique(["stage", "version"]);
        })
        .await
}