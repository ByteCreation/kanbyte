use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("sub_agents", |table| {
            table.id();
            table.string("ticket_reference");
            table.enumeration(
                "role",
                [
                    "brief_reviewer",
                    "spec_writer",
                    "spec_reviewer",
                    "task_builder",
                    "task_reviewer",
                    "task_executor",
                    "task_executor_reviewer",
                    "reviewer_builder",
                    "reviewer_reviewer",
                    "test_builder",
                    "test_reviewer",
                ],
            );
            table.string("name");
            // `<REF> <ROLE-IN-CAPS> <name>` (agent-integration R2/R3); not unique
            // because renames change it (each rename is logged as an event).
            table.string("session_name");
            table.timestamp("archived_at").nullable();
            table.timestamps();

            table.index(["ticket_reference"]);
        })
        .await
}