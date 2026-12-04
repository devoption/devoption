use app::models::User;
use app::support::two_factor;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn users_can_enable_confirm_and_disable_two_factor_authentication(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory().member() {
        password: "secret-password",
    })
    .await?;

    // Wrong password rejects enabling 2FA.
    app.post("/settings/two-factor")
        .acting_as(&user)
        .form([("password", "wrong-password")])
        .await
        .assert_redirect()
        .assert_invalid(&["password"]);

    // Correct password creates a pending (unconfirmed) secret + recovery codes.
    app.post("/settings/two-factor")
        .acting_as(&user)
        .form([("password", "secret-password")])
        .await
        .assert_redirect();

    let pending_user = User::find_or_fail(user.id).await?;
    assert!(pending_user.has_pending_two_factor());
    assert!(!pending_user.has_two_factor_enabled());
    let secret = pending_user
        .two_factor_secret
        .as_deref()
        .expect("secret should be stored")
        .to_owned();

    // Profile exposes QR code + secret only while pending.
    app.get("/settings/profile")
        .acting_as(&pending_user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("settings/Profile")
        .equals("twoFactor.pending", true)
        .equals("twoFactor.enabled", false)
        .equals("twoFactor.secretKey", secret.as_str());

    // Invalid TOTP fails confirmation.
    app.post("/settings/two-factor/confirm")
        .acting_as(&pending_user)
        .form([("code", "000000")])
        .await
        .assert_redirect()
        .assert_invalid(&["code"]);

    // Valid TOTP confirms 2FA and flashes recovery codes.
    let valid_code = current_code(&pending_user.email, &secret)?;
    let confirm = app
        .post("/settings/two-factor/confirm")
        .acting_as(&pending_user)
        .form([("code", valid_code.as_str())])
        .await;
    confirm.assert_redirect();

    let enabled_user = User::find_or_fail(user.id).await?;
    assert!(enabled_user.has_two_factor_enabled());
    assert!(!enabled_user.has_pending_two_factor());

    app.get("/settings/profile")
        .with_cookies_from(&confirm)
        .acting_as(&enabled_user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("settings/Profile")
        .equals("twoFactor.enabled", true)
        .equals("twoFactor.pending", false)
        .equals("twoFactor.qrCode", serde_json::Value::Null)
        .equals("twoFactor.secretKey", serde_json::Value::Null)
        .equals("twoFactor.recoveryCodesRemaining", 8);

    // Regenerating recovery codes replaces existing codes.
    let original_codes = enabled_user
        .two_factor_recovery_codes
        .as_deref()
        .expect("recovery codes should exist")
        .to_vec();

    app.post("/settings/two-factor/recovery-codes")
        .acting_as(&enabled_user)
        .form([("password", "secret-password")])
        .await
        .assert_redirect();

    let refreshed = User::find_or_fail(user.id).await?;
    let new_codes = refreshed
        .two_factor_recovery_codes
        .as_deref()
        .expect("regenerated recovery codes should exist")
        .to_vec();
    assert_eq!(new_codes.len(), 8);
    assert_ne!(original_codes, new_codes);

    // Disabling requires current password and clears 2FA state.
    app.delete("/settings/two-factor")
        .acting_as(&refreshed)
        .form([("password", "wrong-password")])
        .await
        .assert_redirect()
        .assert_invalid(&["password"]);

    app.delete("/settings/two-factor")
        .acting_as(&refreshed)
        .form([("password", "secret-password")])
        .await
        .assert_redirect();

    let disabled = User::find_or_fail(user.id).await?;
    assert!(!disabled.has_two_factor_enabled());
    assert!(disabled.two_factor_secret.is_none());
    assert!(disabled.two_factor_recovery_codes.is_none());

    Ok(())
}

#[laravel::test]
async fn login_enforces_two_factor_challenge_and_prevents_code_replay(app: Application) -> laravel::Result<()> {
    let secret = two_factor::generate_secret();
    let user = create!(User::factory().member() {
        email: "mfa@example.com",
        password: "secret-password",
        two_factor_secret: secret.as_str(),
        two_factor_recovery_codes: two_factor::generate_recovery_codes(),
        two_factor_confirmed_at: laravel::now(),
    })
    .await?;

    // Visiting challenge directly without a pending login redirects to /login.
    app.get("/two-factor-challenge").await.assert_redirect_to("/login");

    // Logging in redirects to the challenge and keeps the session as guest.
    let login = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", "secret-password")])
        .await;

    login.assert_redirect_to("/two-factor-challenge").assert_guest();

    app.get("/two-factor-challenge")
        .with_cookies_from(&login)
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/TwoFactorChallenge");

    // Invalid code stays guest.
    app.post("/two-factor-challenge")
        .with_cookies_from(&login)
        .form([("code", "123456")])
        .await
        .assert_redirect()
        .assert_guest()
        .assert_invalid(&["code"]);

    // Valid TOTP completes login.
    let code = current_code(&user.email, &secret)?;
    let verified = app
        .post("/two-factor-challenge")
        .with_cookies_from(&login)
        .form([("code", code.as_str())])
        .await;

    verified.assert_redirect_to("/dashboard").assert_authenticated_as(&user);

    // Replaying the exact same TOTP step in a fresh login attempt is rejected.
    let second_login = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", "secret-password")])
        .await;
    second_login.assert_redirect_to("/two-factor-challenge").assert_guest();

    app.post("/two-factor-challenge")
        .with_cookies_from(&second_login)
        .form([("code", code.as_str())])
        .await
        .assert_redirect()
        .assert_guest()
        .assert_invalid(&["code"]);

    Ok(())
}

#[laravel::test]
async fn users_can_sign_in_with_a_single_use_recovery_code(app: Application) -> laravel::Result<()> {
    let secret = two_factor::generate_secret();
    let codes = vec!["alpha-11111".to_owned(), "bravo-22222".to_owned()];

    let user = create!(User::factory().member() {
        email: "recovery@example.com",
        password: "secret-password",
        two_factor_secret: secret.as_str(),
        two_factor_recovery_codes: codes,
        two_factor_confirmed_at: laravel::now(),
    })
    .await?;

    let login = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", "secret-password")])
        .await;
    login.assert_redirect_to("/two-factor-challenge").assert_guest();

    // Valid recovery code signs the user in and consumes that code.
    let verified = app
        .post("/two-factor-challenge")
        .with_cookies_from(&login)
        .form([("recovery_code", "ALPHA-11111")])
        .await;

    verified.assert_redirect_to("/dashboard").assert_authenticated_as(&user);

    let updated = User::find_or_fail(user.id).await?;
    assert_eq!(
        updated.two_factor_recovery_codes.as_deref(),
        Some(&vec!["bravo-22222".to_owned()])
    );

    // Reusing the spent recovery code fails.
    let second_login = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", "secret-password")])
        .await;

    app.post("/two-factor-challenge")
        .with_cookies_from(&second_login)
        .form([("recovery_code", "alpha-11111")])
        .await
        .assert_redirect()
        .assert_guest()
        .assert_invalid(&["recovery_code"]);

    Ok(())
}

fn current_code(email: &str, secret: &str) -> laravel::Result<String> {
    let totp = two_factor::build_totp(email, secret)?;
    let now = laravel::now().timestamp().as_second().max(0) as u64;

    Ok(totp.generate(now).to_string())
}
