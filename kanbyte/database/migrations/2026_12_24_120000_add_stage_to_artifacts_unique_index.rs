use laravel::db::Transaction;

/// One artifact per ticket PER STAGE (single-ticket lifecycle; artifacts-
/// and-todos): the one ticket accumulates up to six artifacts as it advances
/// through its stages, so the uniqueness index moves from `ticket_reference`
/// alone to `(ticket_reference, stage)`. The old one-per-ticket index drops;
/// existing rows stay valid (one artifact per stage is a superset of one
/// artifact per ticket — a ticket with a single artifact still satisfies the
/// new index). Forward-only: the landed migrations stay untouched.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("artifacts", |table| {
            table.drop_unique(["ticket_reference"]);
            table
                .unique(["ticket_reference", "stage"])
                .name("artifacts_ticket_reference_stage_unique");
        })
        .await
}