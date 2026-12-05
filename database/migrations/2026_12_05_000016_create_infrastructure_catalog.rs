use laravel::db::{AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("clusters", |table| {
            table.id();
            table.string("name").unique();
            table.string("scope");
            table.foreign_id("organization_id").nullable().constrained().cascade_on_delete();
            table.foreign_id("project_id").nullable().constrained().cascade_on_delete();
            table.timestamps();
            table.check("clusters_owner_matches_scope",
                (col("scope").eq("shared") & col("organization_id").is_null() & col("project_id").is_null())
                | (col("scope").eq("organization") & col("organization_id").is_not_null() & col("project_id").is_null())
                | (col("scope").eq("project") & col("organization_id").is_null() & col("project_id").is_not_null())
            );
        })
        .await?;
    tx.schema()
        .create("cluster_grants", |table| {
            table.id();
            table.foreign_id("cluster_id").constrained().cascade_on_delete();
            table.foreign_id("organization_id").nullable().constrained().cascade_on_delete();
            table.foreign_id("project_id").nullable().constrained().cascade_on_delete();
            table.timestamps();
            table.unique(["cluster_id", "organization_id"]);
            table.unique(["cluster_id", "project_id"]);
            table.check("cluster_grants_single_recipient",
                (col("organization_id").is_not_null() & col("project_id").is_null())
                | (col("organization_id").is_null() & col("project_id").is_not_null())
            );
        })
        .await?;
    tx.schema()
        .create("cluster_nodes", |table| {
            table.id();
            table.foreign_id("cluster_id").constrained().cascade_on_delete();
            table.string("name");
            table.string("architecture");
            table.string("invitation_hash").nullable();
            table.timestamp("invitation_expires_at").nullable();
            table.string("credential_hash").nullable();
            table.timestamp("credential_expires_at").nullable();
            table.timestamp("last_seen_at").nullable();
            table.timestamp("revoked_at").nullable();
            table.timestamps();
            table.unique(["cluster_id", "name"]);
        })
        .await?;
    tx.schema()
        .create("infrastructure_events", |table| {
            table.id();
            table.big_integer("cluster_id");
            table.big_integer("node_id").nullable();
            table.foreign_id("actor_id").nullable().references("users").null_on_delete();
            table.string("event");
            table.string("detail").nullable();
            table.timestamps();
            table.index(["cluster_id", "id"]);
        })
        .await
}
