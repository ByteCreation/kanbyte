use laravel::db::Transaction;

/// Rebuild the `tickets` table dropping `'closed'` from the status `CHECK`
/// (single-ticket lifecycle; ticket-lifecycle): SQLite cannot alter a CHECK
/// constraint in place, so the rebuild pattern applies — create
/// `tickets_new` with the new status enum, copy every row across, drop the
/// old table, rename the replacement into place, then recreate the reference
/// unique index under its original name (SQLite index names are
/// database-global and SQLite has no `ALTER INDEX ... RENAME`, so the index
/// is created only after the old table — and its index — are gone).
///
/// Pre-production: no real `closed` rows exist to reconcile (the chain model
/// never shipped); should a `closed` status value ever appear, the copy fails
/// loudly on the new CHECK rather than silently rewriting history. Forward-
/// only: the landed migrations stay untouched. No foreign keys reference
/// `tickets` (the edges/artifacts/runs/sub-agents/events tables key on the
/// reference STRING), so the drop is clean.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // 1. The replacement table: the original shape (2026_12_20_120000 plus
    //    2026_12_22_120100's assigned_agent), status enum WITHOUT `closed`.
    tx.schema()
        .create("tickets_new", |table| {
            table.id();
            // Stable human-readable reference: unique across all tickets,
            // never changed once minted — preserved across every stage of
            // the one ticket's lifecycle (single-ticket lifecycle). The
            // unique index is created after the swap (SQLite index names are
            // database-global; the old table still holds the original name).
            table.string("reference");
            table.string("title");
            table.text("description");
            table.enumeration("stage", ["brief", "spec", "tasks", "review", "test", "done"]);
            table
                .enumeration("status", ["pending", "green-lit", "in-progress", "done", "inactive"])
                .default("pending");
            table.json("tags").default("[]");
            table.timestamps();
            table.string("assigned_agent").nullable();
        })
        .await?;

    // 2. Copy every row (ids preserved; the explicit column list is
    //    order-independent of the physical column order).
    tx.query(
        "INSERT INTO tickets_new (id, reference, title, description, stage, status, tags, created_at, updated_at, assigned_agent)
         SELECT id, reference, title, description, stage, status, tags, created_at, updated_at, assigned_agent
         FROM tickets",
    )
    .statement()
    .await?;

    // 3. Swap: drop the old table (its unique index drops with it), rename
    //    the replacement into place, then recreate the reference unique
    //    index under its original name.
    tx.schema().drop("tickets").await?;
    tx.schema().rename("tickets_new", "tickets").await?;
    tx.query("CREATE UNIQUE INDEX tickets_reference_unique ON tickets (reference)")
        .statement()
        .await?;
    Ok(())
}