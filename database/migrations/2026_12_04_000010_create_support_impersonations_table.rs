use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("support_impersonations", |table| {
            table.id();
            // Keep actor and target IDs in the audit record even if either account is deleted.
            table.foreign_id("administrator_id");
            table.foreign_id("target_id");
            table.timestamp("expires_at");
            table.timestamp("ended_at").nullable();
            table.string("end_reason").nullable();
            table.timestamps();
        })
        .await?;
    Ok(())
}
