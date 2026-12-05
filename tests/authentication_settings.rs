use app::models::{AuthenticationProvider, ExternalIdentity, Permission, Role, User};
use app::support::two_factor;
use laravel::db::Json;
use laravel::http::client;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use url::Url;

const POLICY: &str = "/admin/auth";
const GOOGLE: &str = "/admin/auth/google";
const GOOGLE_START: &str = "/login/google";
const GOOGLE_CALLBACK: &str = "/login/google/callback";

fn callback(location: &str, code: &str) -> String {
    let location = Url::parse(location).unwrap();
    assert_eq!(location.host_str(), Some("accounts.google.com"));
    assert!(
        location
            .query_pairs()
            .any(|(key, value)| key == "code_challenge_method" && value == "S256")
    );
    let state = location.query_pairs().find(|(key, _)| key == "state").unwrap().1;
    format!("{GOOGLE_CALLBACK}?state={state}&code={code}")
}

#[laravel::test]
async fn only_system_admins_can_manage_authentication_and_disable_self_registration(
    app: Application,
) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let delegate = User::factory().member().create().await?;
    let role =
        create!(Role::factory() { permissions: Json(vec![Permission::AccessAdmin, Permission::ManageUsers]) }).await?;
    delegate.roles().attach(&role).await?;
    app.get(POLICY).await.assert_redirect_to("/login");
    app.get(POLICY).acting_as(&delegate).await.assert_forbidden();
    app.put(GOOGLE)
        .acting_as(&delegate)
        .json(json!({}))
        .await
        .assert_forbidden();
    app.patch(POLICY)
        .acting_as(&delegate)
        .json(json!({}))
        .await
        .assert_forbidden();
    app.get(POLICY)
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("admin/Authentication")
        .equals("registrationEnabled", true)
        .equals("twoFactorPolicy", "optional")
        .equals("googleEnabled", false);
    app.patch(POLICY)
        .acting_as(&admin)
        .json(json!({ "registration_enabled": false, "two_factor_policy": "optional" }))
        .await
        .assert_redirect_to(POLICY);
    app.get("/register").await.assert_not_found();
    app.post("/register")
        .json(json!({ "email": "blocked@example.test" }))
        .await
        .assert_not_found();
    for path in ["/", "/login"] {
        app.get(path)
            .await
            .assert_ok()
            .assert_inertia()
            .equals("registrationEnabled", false);
    }
    app.patch(POLICY)
        .acting_as(&admin)
        .json(json!({ "registration_enabled": true, "two_factor_policy": "optional" }))
        .await
        .assert_redirect_to(POLICY);
    app.get("/register").await.assert_ok();
    Ok(())
}

#[laravel::test]
async fn required_two_factor_gates_existing_sessions_until_setup_and_blocks_disabling(
    app: Application,
) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let member = User::factory().member().create().await?;
    app.patch(POLICY)
        .acting_as(&admin)
        .json(json!({ "registration_enabled": true, "two_factor_policy": "admins" }))
        .await
        .assert_redirect_to(POLICY);
    app.get("/dashboard").acting_as(&member).await.assert_ok();
    app.get(POLICY)
        .acting_as(&admin)
        .await
        .assert_redirect_to("/settings/profile#two-factor");
    let login = app
        .post("/login")
        .form([("email", admin.email.as_str()), ("password", "password")])
        .await;
    let older_session = app
        .post("/login")
        .form([("email", admin.email.as_str()), ("password", "password")])
        .await;
    app.get("/settings/profile")
        .with_cookies_from(&login)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("twoFactor.required", true);
    app.patch("/settings/profile")
        .with_cookies_from(&login)
        .await
        .assert_redirect_to("/settings/profile#two-factor");
    let setup = app
        .post("/settings/two-factor")
        .with_cookies_from(&login)
        .form([("password", "password")])
        .await;
    setup.assert_redirect();
    let pending = User::find_or_fail(admin.id).await?;
    let code = two_factor::build_totp(&admin.email, pending.two_factor_secret.as_deref().unwrap())?
        .generate(laravel::now().timestamp().as_second().max(0) as u64);
    let confirmed = app
        .post("/settings/two-factor/confirm")
        .with_cookies_from(&setup)
        .form([("code", code.to_string().as_str())])
        .await;
    confirmed.assert_redirect();
    app.get(POLICY).with_cookies_from(&confirmed).await.assert_ok();
    app.delete("/settings/two-factor")
        .with_cookies_from(&confirmed)
        .form([("password", "password")])
        .await
        .assert_forbidden();
    app.get(POLICY)
        .with_cookies_from(&older_session)
        .await
        .assert_redirect_to("/login");
    let support = app
        .post(format!("/admin/users/{}/impersonate", member.id))
        .with_cookies_from(&confirmed)
        .await;
    support.assert_redirect_to("/dashboard");
    let restored = app.post("/impersonation/stop").with_cookies_from(&support).await;
    restored.assert_redirect_to("/admin/users");
    app.get(POLICY).with_cookies_from(&restored).await.assert_ok();
    app.post("/organizations")
        .with_cookies_from(&restored)
        .json(json!({ "name": "MFA Workspace", "owner_id": member.id }))
        .await
        .assert_redirect();
    app.patch(POLICY)
        .with_cookies_from(&restored)
        .json(json!({ "registration_enabled": true, "two_factor_policy": "everyone" }))
        .await
        .assert_redirect_to(POLICY);
    app.get("/dashboard")
        .acting_as(&member)
        .await
        .assert_redirect_to("/settings/profile#two-factor");
    app.get("/mfa-workspace")
        .acting_as(&member)
        .await
        .assert_redirect_to("/settings/profile#two-factor");
    Ok(())
}

#[laravel::test]
async fn google_does_not_link_by_email_and_linked_sign_in_still_requires_two_factor(
    app: Application,
) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let mut member = create!(User::factory().member() { email: "teammate@example.test" }).await?;
    app.get(GOOGLE_START).await.assert_not_found();
    app.put(GOOGLE)
        .acting_as(&admin)
        .form([
            ("enabled", "1"),
            ("client_id", "bad client id"),
            ("client_secret", "fixture-bad-secret"),
        ])
        .await
        .assert_redirect()
        .assert_invalid(&["client_id"])
        .assert_session_missing_input("client_secret");
    app.put(GOOGLE)
        .acting_as(&admin)
        .json(json!({ "enabled": true, "client_id": "fixture-google-client" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["client_secret"]);
    let configured = app
        .put(GOOGLE)
        .acting_as(&admin)
        .json(
            json!({ "enabled": true, "client_id": "fixture-google-client", "client_secret": "fixture-google-secret" }),
        )
        .await;
    configured
        .assert_redirect_to(POLICY)
        .assert_session_missing_input("client_secret");
    let view = app.get(POLICY).acting_as(&admin).await;
    view.assert_ok()
        .assert_inertia()
        .equals("googleEnabled", true)
        .equals("googleSecretSaved", true);
    assert!(!view.text().contains("fixture-google-secret"));
    app.get("/login")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("googleEnabled", true);

    let http = client::fake()
        .with(
            "oauth2.googleapis.com/token",
            json!({ "access_token": "fixture-access-token" }),
        )
        .with(
            "openidconnect.googleapis.com/v1/userinfo",
            json!({
                "sub": "google-subject", "email": "teammate@example.test", "email_verified": true
            }),
        );

    let guest_start = app.get(GOOGLE_START).await;
    app.get(format!("{GOOGLE_CALLBACK}?state=incorrect&code=fixture"))
        .with_cookies_from(&guest_start)
        .await
        .assert_redirect_to("/login")
        .assert_guest();
    http.assert_sent_count(0);

    let guest_start = app.get(GOOGLE_START).await;
    let guest_callback = callback(guest_start.header("location").unwrap(), "fixture");
    app.get(&guest_callback)
        .with_cookies_from(&guest_start)
        .await
        .assert_redirect_to("/login")
        .assert_guest();
    assert_eq!(ExternalIdentity::query().count().await?, 0);

    let local = app
        .post("/login")
        .form([("email", member.email.as_str()), ("password", "password")])
        .await;
    let connect = app.post("/settings/auth/google").with_cookies_from(&local).await;
    connect.assert_redirect();
    let link = callback(connect.header("location").unwrap(), "fixture");
    let linked = app.get(&link).with_cookies_from(&connect).await;
    linked.assert_redirect_to("/settings/profile");
    assert_eq!(ExternalIdentity::query().count().await?, 1);

    update!(member {
        two_factor_secret: two_factor::generate_secret(),
        two_factor_recovery_codes: vec!["fixture-recovery".to_owned()],
        two_factor_confirmed_at: laravel::now(),
    })
    .await?;
    let guest_start = app.get(GOOGLE_START).await;
    let sign_in = callback(guest_start.header("location").unwrap(), "fixture");
    let challenge = app.get(&sign_in).with_cookies_from(&guest_start).await;
    challenge.assert_redirect_to("/two-factor-challenge").assert_guest();
    app.post("/two-factor-challenge")
        .with_cookies_from(&challenge)
        .form([("recovery_code", "fixture-recovery")])
        .await
        .assert_redirect_to("/dashboard")
        .assert_authenticated_as(&member);
    app.get(&sign_in)
        .with_cookies_from(&challenge)
        .await
        .assert_redirect_to("/login")
        .assert_guest();

    app.put(GOOGLE)
        .acting_as(&admin)
        .json(json!({ "enabled": false, "client_id": "fixture-google-client" }))
        .await
        .assert_redirect_to(POLICY);
    let provider = AuthenticationProvider::google().await?.unwrap();
    assert_eq!(provider.client_secret.as_str(), "fixture-google-secret");
    app.get(GOOGLE_START).await.assert_not_found();
    Ok(())
}
