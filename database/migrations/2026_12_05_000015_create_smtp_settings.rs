use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("smtp_settings", |table| {
            table.id();
            table.boolean("enabled").default(false);
            table.string("host");
            table.integer("port");
            table.string("encryption");
            table.string("username");
            table.text("smtp_password");
            table.string("sender_email");
            table.string("sender_name");
            table.timestamps();
        })
        .await
}
