use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("ticket_edges", |table| {
            table.id();
            table.enumeration("kind", ["origin", "generated", "closed_by"]);
            // Ticket references are stable human-readable ids (design decision 6);
            // edges key on the reference strings, which are unique on `tickets`.
            table.string("from_reference");
            table.string("to_reference");
            table.timestamps();

            table.unique(["kind", "from_reference", "to_reference"]);
            table.index(["from_reference"]);
            table.index(["to_reference"]);
        })
        .await
}