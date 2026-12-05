use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("cargo_packages", |table| {
            table.id();
            table.foreign_id("organization_id").constrained().cascade_on_delete();
            table
                .foreign_id("repository_id")
                .nullable()
                .constrained()
                .null_on_delete();
            table.string("name");
            table.string("name_key");
            table.timestamps();
            table.unique(["organization_id", "name_key"]);
        })
        .await?;
    tx.schema()
        .create("cargo_versions", |table| {
            table.id();
            table.foreign_id("cargo_package_id").constrained().cascade_on_delete();
            table
                .foreign_id("release_id")
                .nullable()
                .references("repository_releases")
                .null_on_delete();
            table
                .foreign_id("artifact_id")
                .nullable()
                .references("pipeline_artifacts")
                .null_on_delete();
            table.unique(["release_id"]);
            table.unique(["artifact_id"]);
            table.string("version");
            table.json("index_entry");
            table.timestamps();
            table.unique(["cargo_package_id", "version"]);
        })
        .await?;
    Ok(())
}
