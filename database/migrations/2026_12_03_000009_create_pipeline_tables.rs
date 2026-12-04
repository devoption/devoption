use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("pipeline_templates", |table| {
            table.id();
            table.string("kind").unique();
            table.string("image");
            table.boolean("enabled").default(false);
            table.integer("timeout_seconds");
            table.big_integer("revision");
            table.timestamps();
        })
        .await?;
    tx.schema()
        .create("pipeline_runs", |table| {
            table.id();
            table.foreign_id("repository_id").constrained().cascade_on_delete();
            table.string("branch");
            table.string("commit_sha");
            table.string("tree_sha");
            table.string("kind");
            table.string("image");
            table.integer("timeout_seconds");
            table.big_integer("template_revision");
            table.string("status");
            table.text("message").nullable();
            table.timestamps();
            table.unique(["repository_id", "branch", "commit_sha", "template_revision"]);
            table.index(["repository_id", "tree_sha", "template_revision", "status"]);
            table.index(["status", "id"]);
        })
        .await?;
    tx.schema()
        .create("pipeline_artifacts", |table| {
            table.id();
            table
                .foreign_id("run_id")
                .references("pipeline_runs")
                .cascade_on_delete();
            table.string("role");
            table.string("filename");
            table.string("digest");
            table.big_integer("byte_count");
            table.timestamps();
            table.unique(["run_id", "role"]);
            table.index(["digest"]);
        })
        .await?;
    tx.schema()
        .create("pipeline_release_cursors", |table| {
            table.id();
            table.foreign_id("repository_id").constrained().cascade_on_delete();
            table.unique(["repository_id"]);
            table.string("commit_sha");
            table.text("blocked_reason").nullable();
            table.timestamps();
        })
        .await?;
    tx.schema()
        .create("pipeline_promotions", |table| {
            table.id();
            table.foreign_id("repository_id").constrained().cascade_on_delete();
            table
                .foreign_id("run_id")
                .references("pipeline_runs")
                .cascade_on_delete();
            table
                .foreign_id("release_id")
                .nullable()
                .references("repository_releases")
                .cascade_on_delete();
            table.string("commit_sha");
            table.string("tag_name");
            table.text("notes");
            table.timestamps();
            table.unique(["repository_id", "commit_sha"]);
            table.unique(["repository_id", "tag_name"]);
        })
        .await?;
    Ok(())
}
