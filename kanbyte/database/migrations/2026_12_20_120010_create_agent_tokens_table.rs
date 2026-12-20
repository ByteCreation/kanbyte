use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("agent_tokens", |table| {
            table.id();
            // Scoped agent tokens (api-parity R4; task 5.3). Schema only in
            // Phase C — per reviewer N2 no real tokens are seeded or committed;
            // seeded values come from env/gitignored config in Phase E.
            table.string("name");
            table.string("token").unique();
            table.json("scopes").default("[]");
            table.timestamp("revoked_at").nullable();
            table.timestamps();
        })
        .await
}