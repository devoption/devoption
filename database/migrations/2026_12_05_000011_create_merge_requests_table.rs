use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("merge_requests", |table| {
            table.id();
            table.foreign_id("repository_id").constrained().cascade_on_delete();
            table.string("source_branch");
            table.string("target_branch");
            table.string("title");
            table.text("description").nullable();
            table.string("status").default("open");
            table
                .foreign_id("author_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.timestamps();
            table.index(["repository_id", "id"]);
        })
        .await?;
    tx.query(
        "CREATE UNIQUE INDEX merge_requests_open_branches ON merge_requests
         (repository_id, source_branch, target_branch) WHERE status = 'open'",
    )
    .statement()
    .await?;
    Ok(())
}
