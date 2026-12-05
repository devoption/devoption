use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("authentication_settings", |table| {
            table.id();
            table.boolean("registration_enabled").default(true);
            table.string("two_factor_policy").default("optional");
            table.timestamps();
        })
        .await?;
    tx.query("INSERT INTO authentication_settings (id, registration_enabled, two_factor_policy, created_at, updated_at) VALUES (1, TRUE, 'optional', CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)")
        .statement()
        .await?;
    tx.schema()
        .create("authentication_providers", |table| {
            table.id();
            table.string("provider").unique();
            table.boolean("enabled").default(false);
            table.string("client_id");
            table.text("client_secret");
            table.timestamps();
        })
        .await?;
    tx.schema()
        .create("external_identities", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("provider");
            table.string("subject");
            table.timestamps();
            table.unique(["provider", "subject"]);
            table.unique(["user_id", "provider"]);
        })
        .await?;
    Ok(())
}
