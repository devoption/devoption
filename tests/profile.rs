use app::models::User;
use laravel::auth::ResetPasswordEmail;
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::{mail, storage};

#[laravel::test]
async fn guests_are_redirected_from_profile_settings(app: Application) {
    app.get("/settings/profile").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn users_can_update_their_profile_details(app: Application) -> laravel::Result<()> {
    let other = create!(User::factory() {
        email: "other@example.com",
    })
    .await?;

    let user = create!(User::factory().member() {
        first_name: "Derek",
        last_name: "Bourgeois",
        email: "derek@example.com",
    })
    .await?;

    app.get("/settings/profile")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("settings/Profile")
        .equals("auth.user.initials", "DB")
        .equals("auth.user.avatar_url", serde_json::Value::Null);

    // Updating name while keeping the same email succeeds.
    app.patch("/settings/profile")
        .acting_as(&user)
        .form([
            ("first_name", "Derek"),
            ("last_name", "B."),
            ("email", "DEREK@example.com"),
        ])
        .await
        .assert_redirect();

    let updated = User::find_or_fail(user.id).await?;
    assert_eq!(updated.name(), "Derek B.");
    assert_eq!(updated.email, "derek@example.com");
    assert!(updated.email_verified_at.is_some());

    // Changing email to a new address resets email_verified_at.
    app.patch("/settings/profile")
        .acting_as(&updated)
        .form([
            ("first_name", "Derek"),
            ("last_name", "B."),
            ("email", "NewDerek@Example.com"),
        ])
        .await
        .assert_redirect();

    let updated = User::find_or_fail(user.id).await?;
    assert_eq!(updated.email, "newderek@example.com");
    assert!(updated.email_verified_at.is_none());

    // Using another user's email fails validation.
    app.patch("/settings/profile")
        .acting_as(&updated)
        .form([
            ("first_name", "Derek"),
            ("last_name", "B."),
            ("email", other.email.as_str()),
        ])
        .await
        .assert_redirect()
        .assert_invalid(&["email"]);

    Ok(())
}

#[laravel::test]
async fn users_can_upload_replace_and_remove_their_avatar(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let user = User::factory().member().create().await?;

    // Non-image upload is rejected.
    app.post("/settings/avatar")
        .acting_as(&user)
        .attach("avatar", Attachment::from_data(b"not an image".to_vec(), "notes.txt"))
        .await
        .assert_redirect()
        .assert_invalid(&["avatar"]);

    // Uploading a valid PNG stores the avatar and exposes avatar_url.
    app.post("/settings/avatar")
        .acting_as(&user)
        .attach("avatar", Attachment::fake_image("avatar.png", 128, 128))
        .await
        .assert_redirect();

    let user = User::find_or_fail(user.id).await?;
    let first_path = user.avatar_path.clone().expect("avatar_path should be set");
    disk.assert_exists(&first_path).await;

    let expected_url = storage::disk("public")?.url(&first_path).await?;
    let expected_path = expected_url
        .split_once("://")
        .and_then(|(_, rest)| rest.find('/').map(|idx| &rest[idx..]))
        .unwrap_or(expected_url.as_str());

    // Public storage URL serves the uploaded avatar cleanly alongside root namespace routing.
    app.get(expected_path).await.assert_ok();

    app.get("/settings/profile")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("settings/Profile")
        .equals("auth.user.avatar_url", expected_url.as_str());

    // Uploading a second avatar replaces and deletes the old file.
    app.post("/settings/avatar")
        .acting_as(&user)
        .attach("avatar", Attachment::fake_image("avatar2.png", 128, 128))
        .await
        .assert_redirect();

    let user = User::find_or_fail(user.id).await?;
    let second_path = user.avatar_path.clone().expect("replacement avatar_path should be set");
    assert_ne!(first_path, second_path);
    disk.assert_missing(&first_path).await;
    disk.assert_exists(&second_path).await;

    // Removing the avatar clears avatar_path and deletes the stored file.
    app.delete("/settings/avatar").acting_as(&user).await.assert_redirect();

    let user = User::find_or_fail(user.id).await?;
    assert!(user.avatar_path.is_none());
    disk.assert_missing(&second_path).await;

    Ok(())
}

#[laravel::test]
async fn users_can_update_their_password(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory().member() {
        password: "old-password-123",
    })
    .await?;

    // Wrong current password fails validation.
    app.put("/settings/password")
        .acting_as(&user)
        .form([
            ("current_password", "wrong-password"),
            ("password", "new-password-456"),
            ("password_confirmation", "new-password-456"),
        ])
        .await
        .assert_redirect()
        .assert_invalid(&["current_password"]);

    // Valid current password updates the hash.
    app.put("/settings/password")
        .acting_as(&user)
        .form([
            ("current_password", "old-password-123"),
            ("password", "new-password-456"),
            ("password_confirmation", "new-password-456"),
        ])
        .await
        .assert_redirect();

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "new-password-456")])
        .await
        .assert_redirect_to("/dashboard")
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn users_can_delete_their_account(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let user = create!(User::factory().member() {
        password: "delete-me-password",
    })
    .await?;

    app.post("/settings/avatar")
        .acting_as(&user)
        .attach("avatar", Attachment::fake_image("avatar.png", 64, 64))
        .await
        .assert_redirect();

    let user = User::find_or_fail(user.id).await?;
    let avatar_path = user.avatar_path.clone().expect("avatar should exist");

    // Wrong password rejects deletion.
    app.delete("/settings/profile")
        .acting_as(&user)
        .form([("password", "wrong-password")])
        .await
        .assert_redirect()
        .assert_invalid(&["password"]);

    app.assert_model_exists(&user).await;

    // Correct password deletes the user and their avatar.
    app.delete("/settings/profile")
        .acting_as(&user)
        .form([("password", "delete-me-password")])
        .await
        .assert_redirect_to("/")
        .assert_guest();

    app.assert_model_missing(&user).await;
    disk.assert_missing(&avatar_path).await;

    Ok(())
}

#[laravel::test]
async fn guests_can_request_and_complete_a_password_reset(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = create!(User::factory().member() {
        email: "reset@example.com",
        password: "initial-password",
    })
    .await?;

    app.get("/forgot-password")
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/ForgotPassword");

    app.post("/forgot-password")
        .form([("email", "RESET@example.com")])
        .await
        .assert_redirect();

    let emails = mail.queued::<ResetPasswordEmail>();
    assert_eq!(emails.len(), 1);
    let token = emails[0].mailable().token.clone();

    app.get(format!("/reset-password/{token}?email={}", user.email))
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/ResetPassword")
        .equals("expired", false)
        .equals("email", user.email.as_str());

    app.get(format!("/reset-password/invalid-token?email={}", user.email))
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/ResetPassword")
        .equals("expired", true);

    app.post("/reset-password")
        .form([
            ("token", token.as_str()),
            ("email", user.email.as_str()),
            ("password", "brand-new-password"),
            ("password_confirmation", "brand-new-password"),
        ])
        .await
        .assert_redirect_to("/login");

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "brand-new-password")])
        .await
        .assert_redirect_to("/dashboard")
        .assert_authenticated_as(&user);

    Ok(())
}
