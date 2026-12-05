use app::models::{Permission, Role, User};
use laravel::auth::ResetPasswordEmail;
use laravel::db::Json;
use laravel::mail;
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
async fn new_users_require_user_management_permission(app: Application) -> laravel::Result<()> {
    let member = User::factory().member().create().await?;
    let admin_viewer = User::factory().member().create().await?;
    let view_role = create!(Role::factory() {
        permissions: Json(vec![Permission::AccessAdmin]),
    })
    .await?;
    admin_viewer.roles().attach(&view_role).await?;

    app.get("/admin/users/new").await.assert_redirect_to("/login");
    app.post("/admin/users").await.assert_redirect_to("/login");
    app.get("/admin").acting_as(&admin_viewer).await.assert_ok();

    for user in [&member, &admin_viewer] {
        app.get("/admin/users/new").acting_as(user).await.assert_forbidden();
        app.post("/admin/users")
            .acting_as(user)
            .json(json!({ "email": "invalid" }))
            .await
            .assert_forbidden();
    }

    Ok(())
}

#[laravel::test]
async fn user_managers_can_create_approved_members_who_set_their_own_password(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let manager = User::factory().member().create().await?;
    let manage_role = create!(Role::factory() {
        permissions: Json(vec![Permission::AccessAdmin, Permission::ManageUsers]),
    })
    .await?;
    manager.roles().attach(&manage_role).await?;
    let admin_role = Role::find_by_slug(Role::ADMIN).await?.unwrap();

    app.get("/admin/users/new")
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .component("admin/CreateUser");

    app.post("/admin/users")
        .acting_as(&manager)
        .json(json!({ "first_name": "", "last_name": "", "email": "invalid" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["first_name", "last_name", "email"]);

    let form = json!({
        "first_name": "New", "last_name": "Teammate", "email": "New.Member@EXAMPLE.COM",
        "role_ids": [admin_role.id], "password": "untrusted-request-password",
    });
    let login = app
        .post("/login")
        .form([("email", manager.email.as_str()), ("password", "password")])
        .await;
    login.assert_authenticated_as(&manager);
    let created = app
        .post("/admin/users")
        .with_cookies_from(&login)
        .json(form.clone())
        .await;
    created.assert_redirect_to("/admin/users");
    app.get("/admin/users")
        .with_cookies_from(&created)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("auth.user.id", manager.id)
        .flash(
            "toast",
            "Created New Teammate as a Member. Password setup email queued.",
        );

    let user = User::first_where(User::email.eq("new.member@example.com"))
        .await?
        .unwrap();
    assert_eq!(user.name(), "New Teammate");
    assert!(user.is_approved());
    assert!(user.has_role(Role::MEMBER).await?);
    assert!(!user.is_admin().await?);
    assert!(user.email_verified_at.is_none());

    app.post("/admin/users")
        .acting_as(&manager)
        .json(form)
        .await
        .assert_unprocessable()
        .assert_invalid(&["email"]);

    app.post("/login")
        .form([
            ("email", user.email.as_str()),
            ("password", "untrusted-request-password"),
        ])
        .await
        .assert_guest();

    let emails = mail.queued::<ResetPasswordEmail>();
    assert_eq!(emails.len(), 1);
    let token = emails[0].mailable().token.clone();
    app.post("/reset-password")
        .form([
            ("token", token.as_str()),
            ("email", user.email.as_str()),
            ("password", "new-teammate-password"),
            ("password_confirmation", "new-teammate-password"),
        ])
        .await
        .assert_redirect_to("/login");
    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "new-teammate-password")])
        .await
        .assert_redirect_to("/dashboard")
        .assert_authenticated_as(&user);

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
