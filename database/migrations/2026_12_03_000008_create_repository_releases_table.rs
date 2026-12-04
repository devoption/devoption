use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("repository_releases", |table| {
            table.id();
            table.foreign_id("repository_id").constrained().cascade_on_delete();
            table.string("tag_name");
            table.string("tag_object_sha");
            table.string("commit_sha");
            table.string("title");
            table.text("notes").nullable();
            table.json("documentation").nullable();
            table
                .foreign_id("created_by")
                .nullable()
                .references("users")
                .null_on_delete();
            table.timestamps();

            table.unique(["repository_id", "tag_name"]);
            table.index(["repository_id", "id"]);
        })
        .await?;

    Ok(())
}
