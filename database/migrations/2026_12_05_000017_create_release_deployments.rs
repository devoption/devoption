use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("deployment_workers", |table| {
            table.id();
            table
                .foreign_id("node_id")
                .references("cluster_nodes")
                .cascade_on_delete();
            table.timestamp("last_poll_at");
            table.unique(["node_id"]);
        })
        .await?;
    tx.schema()
        .create("release_deployments", |table| {
            table.id();
            table.foreign_id("repository_id").constrained().cascade_on_delete();
            table
                .foreign_id("release_id")
                .references("repository_releases")
                .cascade_on_delete();
            table.foreign_id("run_id").references("pipeline_runs");
            table.foreign_id("cluster_id").constrained();
            table.foreign_id("node_id").references("cluster_nodes");
            table
                .foreign_id("requested_by")
                .nullable()
                .references("users")
                .null_on_delete();
            table.string("digest");
            table.string("status");
            table.string("diagnostic").nullable();
            table.timestamps();
            table.index(["node_id", "status", "id"]);
            table.index(["release_id", "id"]);
        })
        .await
}
