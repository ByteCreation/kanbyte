use laravel::db::Transaction;

/// The agent registry (add-agent-registry D1/D2): kanbyte's own named-agent
/// configuration store — `name` unique (the assignment key), `role` the free
/// label, the optional `model` pin (`providerID/modelID`, consumed at Go time)
/// and `icon` (glyph key or image URL, resolved client-side), and the `enabled`
/// pool flag. Purely additive — no existing table, row, or index is modified.
///
/// No foreign key to `tickets.assigned_agent` (D3): names may be removed later,
/// and an assignment naming a removed agent degrades to the documented
/// fallback instead of blocking the removal.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("agents", |table| {
            table.id();
            table.string("name").unique();
            table.string("role");
            table.string("model").nullable();
            table.string("icon").nullable();
            table.boolean("enabled").default(true);
            table.timestamps();
        })
        .await
}