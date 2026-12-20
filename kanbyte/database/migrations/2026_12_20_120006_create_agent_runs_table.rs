use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("agent_runs", |table| {
            table.id();
            table.string("ticket_reference");
            table
                .enumeration(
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
                )
                .nullable();
            table.string("session_name");
            table.enumeration("status", ["active", "paused", "stalled", "completed"]).default("active");
            table.text("error").nullable();
            // Actual thinking level plus the requested level when a fallback was
            // recorded (agent-integration R2): a fallback exists iff
            // `fallback_requested` is set, and `thinking` is the level actually run.
            table.enumeration("thinking", ["default", "high"]).default("default");
            table.enumeration("fallback_requested", ["default", "high"]).nullable();
            table.integer("signoff_iterations").default(0);
            table.integer("heartbeat_count").default(0);
            // Phase D5 supervisor sweep support: wall-clock liveness next to the
            // domain's heartbeat counter.
            table.timestamp("last_heartbeat_at").nullable();
            table.big_integer("herdr_tab_id").nullable();
            table.timestamps();

            table.index(["ticket_reference"]);
        })
        .await
}