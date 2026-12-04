use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("organizations", |table| {
            table
                .foreign_id("parent_id")
                .nullable()
                .references("organizations")
                .cascade_on_delete();
            table.string("full_path").nullable();
            table.drop_unique(["slug"]);
        })
        .await?;

    tx.query("UPDATE organizations SET full_path = slug WHERE full_path IS NULL")
        .statement()
        .await?;

    tx.schema()
        .alter("organizations", |table| {
            table.string("full_path").change();
            table.unique(["full_path"]);
            table.index(["parent_id"]);
        })
        .await?;

    Ok(())
}
