use laravel::db::{self, AnyTransaction, values};
use serde_json::json;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("roles", |table| {
            table.id();
            table.string("slug").unique();
            table.string("name");
            table.string("description").nullable();
            table.json("permissions");
            table.boolean("is_system").default(false);
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("role_user", |table| {
            table.foreign_id("role_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();

            table.unique(["role_id", "user_id"]);
        })
        .await?;

    tx.schema()
        .alter("users", |table| {
            table.timestamp("approved_at").nullable();
        })
        .await?;

    let now = laravel::now();

    db::table("roles")
        .insert([
            values! {
                slug: "admin",
                name: "Admin",
                description: "Full administrative access to approve accounts, assign roles, and manage the platform.",
                permissions: json!(["admin.access", "users.manage", "roles.manage", "workspace.access"]),
                is_system: true,
                created_at: now.clone(),
                updated_at: now.clone(),
            },
            values! {
                slug: "member",
                name: "Member",
                description: "Standard approved member with access to the DevOption workspace.",
                permissions: json!(["workspace.access"]),
                is_system: true,
                created_at: now.clone(),
                updated_at: now,
            },
        ])
        .await?;

    Ok(())
}
