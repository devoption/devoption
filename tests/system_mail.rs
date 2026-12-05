use app::models::{Permission, Role, User};
use app::support::system_mail::{SenderOverride, SmtpTransport};
use laravel::auth::ResetPasswordEmail;
use laravel::db::Json;
use laravel::mail::{self, Message, Transport};
use laravel::model::create;
use laravel::testing::prelude::*;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

const SETTINGS: &str = "/admin/mail";
const CHECK: &str = "/admin/mail/check";
const PASSWORD: &str = "fixture-smtp-password";

#[laravel::test]
async fn smtp_settings_are_admin_only_and_never_return_the_password(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let delegate = User::factory().member().create().await?;
    let delegated = create!(Role::factory() { permissions: Json(vec![Permission::AccessAdmin]) }).await?;
    delegate.roles().attach(&delegated).await?;

    app.get(SETTINGS).await.assert_redirect_to("/login");
    app.get(SETTINGS).acting_as(&delegate).await.assert_forbidden();
    app.put(SETTINGS).acting_as(&delegate).await.assert_forbidden();
    app.post(CHECK).acting_as(&delegate).await.assert_forbidden();
    app.post(CHECK).acting_as(&admin).await.assert_not_found();

    app.put(SETTINGS)
        .acting_as(&admin)
        .form([
            ("enabled", "1"),
            ("host", "https://provider.invalid/mail"),
            ("port", "587"),
            ("encryption", "start_tls"),
            ("username", "fixture-user"),
            ("smtp_password", PASSWORD),
            ("sender_email", "system@example.test"),
            ("sender_name", "DevOption System"),
        ])
        .await
        .assert_redirect()
        .assert_invalid(&["host"])
        .assert_session_missing_input("smtp_password");
    app.put(SETTINGS)
        .acting_as(&admin)
        .json(smtp_settings(true, "smtp.example.test", 587, PASSWORD))
        .await
        .assert_redirect_to(SETTINGS);
    let response = app.get(SETTINGS).acting_as(&admin).await;
    response
        .assert_ok()
        .assert_inertia()
        .component("admin/Mail")
        .equals("configured", true)
        .equals("settings.port", 587)
        .missing("settings.smtp_password");
    assert!(!response.text().contains(PASSWORD));

    #[derive(laravel::db::FromRow)]
    struct StoredCredential {
        smtp_password: String,
    }
    let saved = laravel::db::query!("SELECT smtp_password FROM smtp_settings WHERE id = 1")
        .select_as::<StoredCredential>()
        .await?;
    assert_eq!(saved.len(), 1);
    assert!(!saved[0].smtp_password.contains(PASSWORD));

    app.put(SETTINGS)
        .acting_as(&admin)
        .json(smtp_settings(true, "rotated.example.test", 587, ""))
        .await
        .assert_unprocessable()
        .assert_invalid(&["smtp_password"]);
    app.put(SETTINGS)
        .acting_as(&admin)
        .json(smtp_settings(false, "smtp.example.test", 587, ""))
        .await
        .assert_redirect_to(SETTINGS);
    let row = app::models::SmtpSetting::saved().await?.unwrap();
    assert!(!row.enabled);
    assert_eq!(row.smtp_password.as_str(), PASSWORD);

    Ok(())
}

#[laravel::test]
async fn password_emails_use_the_configured_sender_and_fall_back_when_disabled(
    app: Application,
) -> laravel::Result<()> {
    let mail = mail::fake();
    let admin = User::factory().admin().create().await?;
    let member = User::factory().member().create().await?;
    app.put(SETTINGS)
        .acting_as(&admin)
        .json(smtp_settings(true, "smtp.example.test", 587, PASSWORD))
        .await
        .assert_redirect_to(SETTINGS);
    app.post("/forgot-password")
        .form([("email", member.email.as_str())])
        .await
        .assert_redirect();
    app.post("/admin/users")
        .acting_as(&admin)
        .json(json!({ "first_name": "New", "last_name": "Member", "email": "new@example.test" }))
        .await
        .assert_redirect_to("/admin/users");
    let queued = mail.queued::<SenderOverride<ResetPasswordEmail>>();
    assert_eq!(queued.len(), 2);
    assert!(queued[0].has_to(&member.email));
    assert!(queued[1].has_to("new@example.test"));
    for message in queued {
        assert_eq!(message.from().email(), "system@example.test");
        assert_eq!(message.from().name(), Some("DevOption System"));
        assert!(message.html().unwrap().contains("/reset-password/"));
    }
    assert!(mail.queued::<ResetPasswordEmail>().is_empty());

    app.put(SETTINGS)
        .acting_as(&admin)
        .json(smtp_settings(false, "smtp.example.test", 587, ""))
        .await
        .assert_redirect_to(SETTINGS);
    app.post("/forgot-password")
        .form([("email", admin.email.as_str())])
        .await
        .assert_redirect();
    let fallback = mail.queued::<ResetPasswordEmail>();
    assert_eq!(fallback.len(), 1);
    assert_eq!(fallback[0].from().email(), laravel::config().mail.from.email());
    Ok(())
}

#[laravel::test]
async fn smtp_requires_starttls_before_authentication_or_delivery(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await?;
    let port = listener.local_addr()?.port();
    app.put(SETTINGS)
        .acting_as(&admin)
        .json(smtp_settings(true, "127.0.0.1", port, PASSWORD))
        .await
        .assert_redirect_to(SETTINGS);
    let received = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        socket.write_all(b"220 test ESMTP\r\n").await.unwrap();
        let mut stream = BufReader::new(socket);
        let mut line = String::new();
        stream.read_line(&mut line).await.unwrap();
        assert!(line.starts_with("EHLO "));
        stream
            .get_mut()
            .write_all(b"250-test\r\n250 AUTH PLAIN\r\n")
            .await
            .unwrap();
        line.clear();
        stream.read_line(&mut line).await.unwrap();
        line
    });
    let email = mail::render(
        Message::new()
            .from("system@example.test")
            .to("recipient@example.test")
            .text("Test."),
    )?;
    let result = SmtpTransport.send(&email).await;
    assert!(result.is_err());
    let next_line = tokio::time::timeout(std::time::Duration::from_secs(3), received)
        .await
        .unwrap()
        .unwrap();
    assert!(
        next_line.is_empty() || next_line == "QUIT\r\n",
        "relay received a command before TLS"
    );
    Ok(())
}

fn smtp_settings(enabled: bool, host: &str, port: u16, password: &str) -> serde_json::Value {
    json!({
        "enabled": enabled, "host": host, "port": port, "encryption": "start_tls",
        "username": "fixture-user", "smtp_password": password,
        "sender_email": "system@example.test", "sender_name": "DevOption System",
    })
}
