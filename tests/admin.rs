use app::models::{Role, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn non_admins_cannot_access_the_admin_dashboard(app: Application) -> laravel::Result<()> {
    let pending = User::factory().pending().create().await?;
    let member = User::factory().member().create().await?;

    app.get("/admin").await.assert_redirect_to("/login");

    app.get("/admin")
        .acting_as(&pending)
        .await
        .assert_redirect_to("/pending-approval");

    app.get("/admin").acting_as(&member).await.assert_forbidden();
    app.get("/admin/users").acting_as(&member).await.assert_forbidden();
    app.get("/admin/roles").acting_as(&member).await.assert_forbidden();

    app.patch(format!("/admin/users/{}", pending.id))
        .acting_as(&member)
        .json(json!({ "approved": true, "role_ids": [] }))
        .await
        .assert_forbidden();

    app.delete(format!("/admin/users/{}", pending.id))
        .acting_as(&member)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn admins_can_approve_assign_roles_revoke_and_remove_users(app: Application) -> laravel::Result<()> {
    let admin = create!(User::factory().admin() {
        first_name: "Derek",
        last_name: "Bourgeois",
        email: "derek@workspace.example.test",
    })
    .await?;

    let pending = create!(User::factory().pending() {
        first_name: "New",
        last_name: "Member",
        email: "newbie@example.com",
    })
    .await?;

    let member_role = Role::find_by_slug(Role::MEMBER)
        .await?
        .expect("member role should be seeded by migration");
    let admin_role = Role::find_by_slug(Role::ADMIN)
        .await?
        .expect("admin role should be seeded by migration");

    // Admin overview renders with pending count and stats.
    app.get("/admin")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("admin/Overview")
        .equals("stats.totalUsers", 2)
        .equals("stats.pendingUsers", 1)
        .equals("stats.approvedUsers", 1)
        .equals("stats.adminUsers", 1)
        .equals("admin.pendingUsersCount", 1);

    // Admin users directory supports status & search filters.
    app.get("/admin/users?status=pending&search=newbie")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("admin/Users")
        .equals("filters.status", "pending")
        .equals("filters.search", "newbie");

    // Admin roles page renders the permissions matrix.
    app.get("/admin/roles")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("admin/Roles");

    // Approving without selecting a role is rejected.
    app.patch(format!("/admin/users/{}", pending.id))
        .acting_as(&admin)
        .json(json!({ "approved": true, "role_ids": [] }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["role_ids"]);

    // Approving with the Member role unlocks dashboard access.
    app.patch(format!("/admin/users/{}", pending.id))
        .acting_as(&admin)
        .json(json!({ "approved": true, "role_ids": [member_role.id] }))
        .await
        .assert_redirect();

    let approved_user = User::find_or_fail(pending.id).await?;
    assert!(approved_user.is_approved());
    assert!(approved_user.has_access().await?);
    assert!(approved_user.has_role(Role::MEMBER).await?);
    assert!(!approved_user.is_admin().await?);

    app.get("/dashboard")
        .acting_as(&approved_user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Dashboard");

    // Approved user visiting /pending-approval is redirected to /dashboard.
    app.get("/pending-approval")
        .acting_as(&approved_user)
        .await
        .assert_redirect_to("/dashboard");

    // Admin cannot remove their own Admin role, revoke their own approval, or delete themselves.
    app.patch(format!("/admin/users/{}", admin.id))
        .acting_as(&admin)
        .json(json!({ "approved": true, "role_ids": [member_role.id] }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["role_ids"]);

    app.patch(format!("/admin/users/{}", admin.id))
        .acting_as(&admin)
        .json(json!({ "approved": false, "role_ids": [] }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["approved"]);

    app.delete(format!("/admin/users/{}", admin.id))
        .acting_as(&admin)
        .await
        .assert_forbidden();

    // Promoting another user to Admin grants admin dashboard access.
    app.patch(format!("/admin/users/{}", approved_user.id))
        .acting_as(&admin)
        .json(json!({ "approved": true, "role_ids": [admin_role.id] }))
        .await
        .assert_redirect();

    let promoted = User::find_or_fail(approved_user.id).await?;
    assert!(promoted.is_admin().await?);
    app.get("/admin").acting_as(&promoted).await.assert_ok();

    // Revoking access removes roles and returns the user to /pending-approval.
    app.patch(format!("/admin/users/{}", promoted.id))
        .acting_as(&admin)
        .json(json!({ "approved": false, "role_ids": [] }))
        .await
        .assert_redirect();

    let revoked = User::find_or_fail(promoted.id).await?;
    assert!(!revoked.is_approved());
    assert!(!revoked.has_access().await?);

    app.get("/dashboard")
        .acting_as(&revoked)
        .await
        .assert_redirect_to("/pending-approval");

    // Admin can delete the other user.
    app.delete(format!("/admin/users/{}", revoked.id))
        .acting_as(&admin)
        .await
        .assert_redirect();

    app.assert_model_missing(&revoked).await;

    Ok(())
}
