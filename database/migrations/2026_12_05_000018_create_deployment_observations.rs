use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("node_observations", |table| {
            table.id();
            table
                .foreign_id("node_id")
                .references("cluster_nodes")
                .cascade_on_delete();
            table.unique(["node_id"]);
            table.integer("cpu_count");
            table.integer("load_millis");
            table.big_integer("memory_used");
            table.big_integer("memory_total");
            table.big_integer("disk_used");
            table.big_integer("disk_total");
            table.timestamp("sampled_at");
        })
        .await?;
    tx.schema()
        .create("deployment_observations", |table| {
            table.id();
            table
                .foreign_id("deployment_id")
                .references("release_deployments")
                .cascade_on_delete();
            table.unique(["deployment_id"]);
            table.string("endpoint").nullable();
            table.boolean("healthy");
            table.text("logs").nullable();
            table.timestamp("sampled_at");
        })
        .await
}
