use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn guests_can_view_auth_pages(app: Application) {
    app.get("/login")
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/Login");

    app.get("/register")
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/Register");
}

#[laravel::test]
async fn guests_are_redirected_from_dashboard_to_login(app: Application) {
    app.get("/dashboard").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn newly_registered_users_await_admin_approval(app: Application) -> laravel::Result<()> {
    let response = app
        .post("/register")
        .form([
            ("first_name", "Ada"),
            ("last_name", "Lovelace"),
            ("email", "Ada@Example.com"),
            ("password", "correct-horse-battery"),
            ("password_confirmation", "correct-horse-battery"),
        ])
        .await;

    response.assert_redirect_to("/pending-approval").assert_authenticated();

    app.assert_database_has(
        "users",
        json!({
            "first_name": "Ada",
            "last_name": "Lovelace",
            "email": "ada@example.com",
            "approved_at": serde_json::Value::Null,
        }),
    )
    .await;

    app.get("/pending-approval")
        .with_cookies_from(&response)
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/PendingApproval")
        .equals("auth.user.first_name", "Ada")
        .equals("auth.user.last_name", "Lovelace")
        .equals("auth.user.name", "Ada Lovelace")
        .equals("auth.user.email", "ada@example.com")
        .equals("auth.user.approved", false)
        .equals("auth.user.has_access", false);

    app.get("/dashboard")
        .with_cookies_from(&response)
        .await
        .assert_redirect_to("/pending-approval");

    app.get("/settings/profile")
        .with_cookies_from(&response)
        .await
        .assert_redirect_to("/pending-approval");

    Ok(())
}

#[laravel::test]
async fn registration_validates_duplicate_email_and_password_confirmation(app: Application) -> laravel::Result<()> {
    create!(User::factory() {
        email: "taken@example.com",
    })
    .await?;

    app.post("/register")
        .form([
            ("first_name", "Jane"),
            ("last_name", "Doe"),
            ("email", "TAKEN@example.com"),
            ("password", "correct-horse-battery"),
            ("password_confirmation", "different-password"),
        ])
        .await
        .assert_redirect()
        .assert_guest()
        .assert_invalid(&["email", "password"]);

    Ok(())
}

#[laravel::test]
async fn users_can_log_in_and_log_out(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory().member() {
        first_name: "Grace",
        last_name: "Hopper",
        email: "grace@example.com",
        password: "correct-horse-battery",
    })
    .await?;

    let login = app
        .post("/login")
        .form([("email", "Grace@Example.com"), ("password", "correct-horse-battery")])
        .await;

    login.assert_redirect_to("/dashboard").assert_authenticated_as(&user);

    app.get("/dashboard")
        .with_cookies_from(&login)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Dashboard")
        .equals("auth.user.name", "Grace Hopper");

    let logout = app.post("/logout").with_cookies_from(&login).await;

    logout.assert_redirect_to("/").assert_guest();

    app.get("/dashboard")
        .with_cookies_from(&logout)
        .await
        .assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn login_rejects_invalid_credentials_and_throttles_failures(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() {
        email: "ian@example.com",
        password: "correct-horse-battery",
    })
    .await?;

    for _ in 0..5 {
        app.post("/login")
            .form([("email", user.email.as_str()), ("password", "wrong-password")])
            .await
            .assert_redirect()
            .assert_guest()
            .assert_invalid(&["email"]);
    }

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "correct-horse-battery")])
        .await
        .assert_status(429)
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn authenticated_users_are_redirected_away_from_guest_pages(app: Application) -> laravel::Result<()> {
    let user = User::factory().member().create().await?;

    app.get("/login")
        .acting_as(&user)
        .await
        .assert_redirect_to("/dashboard");

    app.get("/register")
        .acting_as(&user)
        .await
        .assert_redirect_to("/dashboard");

    Ok(())
}
