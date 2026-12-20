use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("events", |table| {
            table.id();
            // Append-only event log (design decision 5; history-and-event-log R1).
            // `seq` is the global append order assigned by the log; there is no
            // update or delete path on the event log by design.
            table.big_integer("seq").unique();
            table.string("ticket_reference");
            // `kind` stores the event variant; `stage` is populated only for
            // `stage_triggered` (the one EventKind variant that carries data).
            table.string("kind");
            table.string("stage").nullable();
            table.string("actor");
            table.text("detail");
            table.timestamp("occurred_at");
            table.timestamps();

            table.index(["ticket_reference", "seq"]);
        })
        .await
}