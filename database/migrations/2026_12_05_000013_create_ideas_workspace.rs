use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("feedback_keys", |table| {
            table.id();
            table.foreign_id("project_id").constrained().cascade_on_delete();
            table
                .foreign_id("created_by")
                .nullable()
                .references("users")
                .null_on_delete();
            table.string("name");
            table.string("prefix");
            table.string("secret_hash").unique();
            table.timestamp("expires_at");
            table.timestamp("revoked_at").nullable();
            table.timestamps();
            table.index(["project_id", "id"]);
        })
        .await?;

    tx.schema()
        .create("ideas", |table| {
            table.id();
            table
                .foreign_id("organization_id")
                .nullable()
                .constrained()
                .cascade_on_delete();
            table
                .foreign_id("project_id")
                .nullable()
                .constrained()
                .cascade_on_delete();
            table
                .foreign_id("author_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table
                .foreign_id("owner_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table
                .foreign_id("feedback_key_id")
                .nullable()
                .constrained()
                .null_on_delete();
            table.string("intake_id").nullable();
            table.string("title");
            table.text("description").nullable();
            table.string("kind");
            table.string("status");
            table.text("decision_note").nullable();
            table.timestamps();
            table.index(["status", "id"]);
            table.index(["organization_id", "id"]);
            table.index(["project_id", "id"]);
            table.unique(["feedback_key_id", "intake_id"]);
        })
        .await?;

    tx.schema()
        .create("idea_arguments", |table| {
            table.id();
            table.foreign_id("idea_id").constrained().cascade_on_delete();
            table
                .foreign_id("author_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.string("side");
            table.text("body");
            table.integer("weight").nullable();
            table.timestamps();
            table.index(["idea_id", "id"]);
        })
        .await?;

    tx.schema()
        .create("idea_tasks", |table| {
            table.id();
            table.foreign_id("idea_id").constrained().cascade_on_delete();
            table
                .foreign_id("assignee_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.string("title");
            table.string("status");
            table.timestamps();
            table.index(["idea_id", "id"]);
            table.index(["assignee_id", "status"]);
        })
        .await?;
    Ok(())
}
