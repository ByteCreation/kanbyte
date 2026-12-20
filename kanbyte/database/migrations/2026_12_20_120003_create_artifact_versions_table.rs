use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("artifact_versions", |table| {
            table.id();
            table.foreign_id("artifact_id").constrained();
            // Append-only versions: strictly increasing per artifact, never
            // overwritten (artifacts-and-todos R1). The unique index is the
            // DB-backed guard against duplicate or re-numbered appends.
            table.integer("version");
            table.text("content");
            table.timestamps();

            table.unique(["artifact_id", "version"]);
        })
        .await
}