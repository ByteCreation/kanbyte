use laravel::db::Transaction;

/// The settings override store (add-settings-page D1): `key` PK, the raw
/// override value, and the write's audit stamp (`updated_by` = the actor
/// channel, `updated_at` = when).
///
/// Overrides ONLY — env values and secrets never land here (D5); the change
/// history lives in the append-only event log (`config_changed`), not in this
/// table (D1: small, current-state store + event-log history).
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("settings", |table| {
            table.string("key");
            table.text("value");
            table.string("updated_by");
            table.timestamp("updated_at");

            table.primary(["key"]);
        })
        .await
}