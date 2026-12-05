use std::time::Duration;

use app::models::{Permission, Role, SupportImpersonation, User};
use laravel::db::Json;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

const STOP: &str = "/impersonation/stop";

fn start(user: &User) -> String {
    format!("/admin/users/{}/impersonate", user.id)
}

#[laravel::test]
async fn administrators_can_view_as_a_member_and_return_to_the_filtered_users_list(
    app: Application,
) -> laravel::Result<()> {
    let administrator = User::factory().admin().create().await?;
    let user = User::factory().member().create().await?;
    let filters = "status=approved&search=Ada+%26+Co";
    let users_url = format!("/admin/users?{filters}");

    let login = app
        .post("/login")
        .form([("email", administrator.email.as_str()), ("password", "password")])
        .await;
    login.assert_authenticated_as(&administrator);

    app.get(&users_url)
        .with_cookies_from(&login)
        .await
        .assert_ok()
        .assert_inertia()
        .component("admin/Users")
        .equals("canImpersonate", true);

    let started = app
        .post(format!("{}?{filters}", start(&user)))
        .with_cookies_from(&login)
        .await;
    started.assert_redirect_to("/dashboard").assert_authenticated_as(&user);
    app.get("/admin/users")
        .with_cookies_from(&login)
        .await
        .assert_redirect_to("/login");
    app.get("/dashboard")
        .with_cookies_from(&started)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("auth.user.id", user.id)
        .equals("auth.impersonating", true);
    app.get("/admin/users")
        .with_cookies_from(&started)
        .await
        .assert_forbidden();
    app.get("/settings/profile")
        .with_cookies_from(&started)
        .await
        .assert_forbidden();
    app.post("/settings/tokens")
        .with_cookies_from(&started)
        .await
        .assert_forbidden();
    app.post("/any-org/-/members")
        .with_cookies_from(&started)
        .await
        .assert_forbidden();
    app.post(start(&administrator))
        .with_cookies_from(&started)
        .await
        .assert_forbidden();

    let audit = SupportImpersonation::first_where(SupportImpersonation::target_id.eq(user.id))
        .await?
        .unwrap();
    assert_eq!(audit.administrator_id, administrator.id);
    assert!(audit.ended_at.is_none());
    let returned = app.post(STOP).with_cookies_from(&started).await;
    returned
        .assert_redirect_to(&users_url)
        .assert_authenticated_as(&administrator);
    app.get(&users_url)
        .with_cookies_from(&returned)
        .await
        .assert_ok()
        .assert_inertia()
        .component("admin/Users")
        .equals("filters.status", "approved")
        .equals("filters.search", "Ada & Co")
        .equals("auth.user.id", administrator.id)
        .equals("auth.impersonating", false);
    app.get("/dashboard")
        .with_cookies_from(&started)
        .await
        .assert_redirect_to("/login");
    app.post(STOP).with_cookies_from(&returned).await.assert_forbidden();
    assert_eq!(
        SupportImpersonation::find_or_fail(audit.id)
            .await?
            .end_reason
            .as_deref(),
        Some("returned")
    );
    Ok(())
}

#[laravel::test]
async fn ending_an_unfiltered_support_session_returns_to_admin_users(app: Application) -> laravel::Result<()> {
    let administrator = User::factory().admin().create().await?;
    let user = User::factory().member().create().await?;
    let started = app.post(start(&user)).acting_as(&administrator).await;
    started.assert_redirect_to("/dashboard");
    app.post(STOP)
        .with_cookies_from(&started)
        .await
        .assert_redirect_to("/admin/users")
        .assert_authenticated_as(&administrator);
    Ok(())
}

#[laravel::test]
async fn impersonation_rejects_non_admin_actors_and_ineligible_targets(app: Application) -> laravel::Result<()> {
    let administrator = User::factory().admin().create().await?;
    let other_administrator = User::factory().admin().create().await?;
    let delegated_operator = User::factory().member().create().await?;
    let member = User::factory().member().create().await?;
    let pending = User::factory().pending().create().await?;
    let role = create!(Role {
        slug: "user-operator",
        name: "User operator",
        permissions: Json(vec![Permission::AccessAdmin, Permission::ManageUsers]),
    })
    .await?;
    delegated_operator.roles().attach(&role).await?;

    app.get("/admin/users")
        .acting_as(&delegated_operator)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("canImpersonate", false);
    app.post(start(&member)).await.assert_redirect_to("/login");
    app.post(start(&member)).acting_as(&member).await.assert_forbidden();
    app.post(start(&member))
        .acting_as(&delegated_operator)
        .await
        .assert_forbidden();
    app.post(start(&administrator))
        .acting_as(&administrator)
        .await
        .assert_forbidden();
    app.post(start(&other_administrator))
        .acting_as(&administrator)
        .await
        .assert_forbidden();
    app.post(start(&delegated_operator))
        .acting_as(&administrator)
        .await
        .assert_forbidden();
    app.post(start(&pending))
        .acting_as(&administrator)
        .await
        .assert_forbidden();
    app.post(STOP).acting_as(&member).await.assert_forbidden();
    assert_eq!(SupportImpersonation::query().count().await?, 0);
    Ok(())
}

#[laravel::test]
async fn expired_or_revoked_impersonations_do_not_restore_admin_access(app: Application) -> laravel::Result<()> {
    let mut administrator = User::factory().admin().create().await?;
    let user = User::factory().member().create().await?;
    for reason in ["expired", "revoked"] {
        let started = app.post(start(&user)).acting_as(&administrator).await;
        started.assert_redirect_to("/dashboard");
        let mut record = SupportImpersonation::query()
            .order_by(SupportImpersonation::id.desc())
            .first()
            .await?
            .unwrap();
        if reason == "expired" {
            let past = laravel::now().timestamp().checked_sub(Duration::from_secs(1))?;
            update!(record { expires_at: past }).await?;
        } else {
            update!(administrator {
                approved_at: None::<Timestamp>
            })
            .await?;
        }
        let rejected = app.post(STOP).with_cookies_from(&started).await;
        rejected.assert_redirect_to("/login");
        app.get("/dashboard")
            .with_cookies_from(&rejected)
            .await
            .assert_redirect_to("/login");
        assert_eq!(
            SupportImpersonation::find_or_fail(record.id)
                .await?
                .end_reason
                .as_deref(),
            Some(reason)
        );
    }
    Ok(())
}

#[laravel::test]
async fn signing_out_of_impersonation_does_not_sign_out_the_target(app: Application) -> laravel::Result<()> {
    let administrator = User::factory().admin().create().await?;
    let user = User::factory().member().create().await?;
    let their_login = app
        .post("/login")
        .form([
            ("email", user.email.as_str()),
            ("password", "password"),
            ("remember", "1"),
        ])
        .await;
    their_login.assert_authenticated_as(&user);

    let started = app.post(start(&user)).acting_as(&administrator).await;
    let stopped = app.post("/logout").with_cookies_from(&started).await;
    stopped.assert_redirect_to("/login");
    app.get("/dashboard")
        .with_cookies_from(&stopped)
        .await
        .assert_redirect_to("/login");
    app.get("/dashboard")
        .with_cookies_from(&their_login)
        .await
        .assert_authenticated_as(&user);
    let after = User::find_or_fail(user.id).await?;
    assert!(after.remember_token.is_some());
    let record = SupportImpersonation::first_where(SupportImpersonation::target_id.eq(user.id))
        .await?
        .unwrap();
    assert_eq!(record.end_reason.as_deref(), Some("signed_out"));
    Ok(())
}
