use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::invalid;
use serde_json::json;

use crate::models::{SmtpEncryption, SmtpSetting, User};
use crate::support::system_mail;

#[laravel::input]
#[validate(authenticated)]
struct SmtpChanges {
    enabled: bool,
    #[validate(required, max_length(253))]
    host: String,
    #[validate(min_value(1), max_value(65535))]
    port: i32,
    encryption: SmtpEncryption,
    #[validate(required, max_length(255))]
    username: String,
    #[validate(max_length(512))]
    smtp_password: Option<String>,
    #[validate(required, email, max_length(254))]
    sender_email: String,
    #[validate(required, max_length(120))]
    sender_name: String,
}

async fn authorize(actor: &User) -> laravel::Result<()> {
    laravel::abort_unless(actor.is_admin().await?, 403)
}

pub async fn edit(Authenticated(actor): Authenticated<User>) -> laravel::Result<Page> {
    authorize(&actor).await?;
    let settings = SmtpSetting::saved().await?;
    Ok(inertia::render(
        "admin/Mail",
        props! {
            configured => settings.is_some(),
            fallbackMailer => &laravel::config().mail.default,
            settings => settings.map(|settings| json!({
                "enabled": settings.enabled,
                "host": settings.host,
                "port": settings.port,
                "encryption": settings.encryption,
                "username": settings.username,
                "sender_email": settings.sender_email,
                "sender_name": settings.sender_name,
            })),
        },
    ))
}

pub async fn update(Authenticated(actor): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    authorize(&actor).await?;
    let form: SmtpChanges = request.validate().await?;
    let host = form.host.trim().to_ascii_lowercase();
    if !valid_hostname(&host) {
        invalid!(host => "Enter the SMTP server hostname without a URL or port.");
    }
    let username = form.username.trim();
    if username.is_empty() || username.chars().any(char::is_control) {
        invalid!(username => "Enter a valid SMTP username.");
    }
    let sender_name = form.sender_name.trim();
    if sender_name.is_empty() || sender_name.chars().any(char::is_control) {
        invalid!(sender_name => "Enter a valid sender name.");
    }
    let password = form.smtp_password.as_deref().filter(|value| !value.is_empty());

    if let Some(mut current) = SmtpSetting::saved().await? {
        if let Some(password) = password {
            update!(current {
                enabled: form.enabled,
                host,
                port: form.port,
                encryption: form.encryption,
                username,
                smtp_password: password,
                sender_email: form.sender_email,
                sender_name,
            })
            .await?;
        } else {
            if current.host != host
                || current.port != form.port
                || current.encryption != form.encryption
                || current.username != username
            {
                invalid!(smtp_password => "Enter the SMTP password again when changing the relay or username.");
            }
            update!(current {
                enabled: form.enabled,
                sender_email: form.sender_email,
                sender_name,
            })
            .await?;
        }
    } else {
        let Some(password) = password else {
            invalid!(smtp_password => "Enter your SMTP password or SMTP token.");
        };
        create!(SmtpSetting {
            id: 1,
            enabled: form.enabled,
            host,
            port: form.port,
            encryption: form.encryption,
            username,
            smtp_password: password,
            sender_email: form.sender_email,
            sender_name,
        })
        .await?;
    }

    inertia::flash("toast", "System email settings saved.")?;
    Ok(Redirect::to("/admin/mail"))
}

pub async fn test_connection(Authenticated(actor): Authenticated<User>) -> laravel::Result<Redirect> {
    authorize(&actor).await?;
    let settings = SmtpSetting::saved().await?.or_abort(404)?;
    let throttle = format!("smtp-connection-check:{}", actor.id);
    let limit = Limit::per_minute(3);
    rate_limit::check(&throttle, limit).await??;
    rate_limit::hit(&throttle, limit).await?;

    let result = match system_mail::check_connection(&settings).await {
        Ok(()) => "Connected and authenticated with the SMTP relay. No email was sent.".to_owned(),
        Err(error) => format!("SMTP connection check failed. {error}"),
    };
    inertia::flash("toast", result)?;
    Ok(Redirect::to("/admin/mail"))
}

fn valid_hostname(host: &str) -> bool {
    !host.is_empty()
        && host.split('.').all(|part| {
            !part.is_empty()
                && part.len() <= 63
                && !part.starts_with('-')
                && !part.ends_with('-')
                && part.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        })
}
