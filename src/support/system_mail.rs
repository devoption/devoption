use std::time::Duration;

use laravel::auth::{Passwords, ResetPasswordEmail};
use laravel::mail::{self, Address, Email, Mailable, Message, SentMessage, Transport};
use laravel::prelude::*;
use lettre::address::Envelope;
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Tokio1Executor};

use crate::http::handlers::password_resets;
use crate::models::{SmtpEncryption, SmtpSetting, User};

pub const MAILER: &str = "system-smtp";
const CONNECTION_TIMEOUT: Duration = Duration::from_secs(8);
const TOTAL_TIMEOUT: Duration = Duration::from_secs(15);

pub struct SenderOverride<M>(M, Address);

impl<M: Mailable> Mailable for SenderOverride<M> {
    fn build(&self) -> laravel::Result<Message> {
        Ok(self.0.build()?.from(self.1.clone()))
    }
}

pub async fn queue<M: Mailable>(recipients: impl mail::Recipients, message: M) -> laravel::Result<()> {
    if let Some(settings) = SmtpSetting::active().await? {
        let sender = Address::new(&settings.sender_email).with_name(&settings.sender_name);
        mail::mailer(MAILER)
            .to(recipients)
            .queue(SenderOverride(message, sender))
            .await
    } else {
        mail::to(recipients).queue(message).await
    }
}

pub async fn password_setup(passwords: &Passwords<User>, email: &str) -> laravel::Result<()> {
    passwords
        .send_reset_link_with(email, async |user, token| {
            let url = route!(password_resets::edit, token = token.as_str(), email = email)?;
            queue(&user, ResetPasswordEmail { url, token }).await
        })
        .await
}

pub struct SmtpTransport;

impl Transport for SmtpTransport {
    async fn send(&self, email: &Email) -> laravel::Result<SentMessage> {
        let settings = SmtpSetting::active()
            .await?
            .ok_or_else(|| laravel::Error::msg("System SMTP is disabled."))?;
        if !email.from().email().eq_ignore_ascii_case(&settings.sender_email) {
            return Err(laravel::Error::msg(
                "The system SMTP sender changed after this message was queued.",
            ));
        }
        let session = smtp_client(&settings)?;
        let envelope = smtp_envelope(email)?;
        let mime = email.to_mime().await?;
        tokio::time::timeout(TOTAL_TIMEOUT, session.send_raw(&envelope, &mime))
            .await
            .map_err(|_| laravel::Error::msg("The system SMTP relay timed out."))?
            .map_err(|error| relay_error(&error))?;
        Ok(SentMessage::new(email.id()))
    }
}

pub async fn check_connection(settings: &SmtpSetting) -> laravel::Result<()> {
    let session = smtp_client(settings)?;
    let ready = tokio::time::timeout(TOTAL_TIMEOUT, session.test_connection())
        .await
        .map_err(|_| laravel::Error::msg("The SMTP relay timed out."))?
        .map_err(|error| relay_error(&error))?;
    if !ready {
        return Err(laravel::Error::msg("The SMTP relay closed the connection."));
    }
    Ok(())
}

fn smtp_client(settings: &SmtpSetting) -> laravel::Result<AsyncSmtpTransport<Tokio1Executor>> {
    let builder = match settings.encryption {
        SmtpEncryption::StartTls => AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&settings.host),
        SmtpEncryption::Tls => AsyncSmtpTransport::<Tokio1Executor>::relay(&settings.host),
    }
    .map_err(|_| laravel::Error::msg("Could not configure TLS for the SMTP relay."))?;
    Ok(builder
        .port(u16::try_from(settings.port).map_err(|_| laravel::Error::msg("Invalid SMTP port."))?)
        .timeout(Some(CONNECTION_TIMEOUT))
        .credentials(Credentials::new(
            settings.username.clone(),
            settings.smtp_password.as_str().to_owned(),
        ))
        .build())
}

fn smtp_envelope(email: &Email) -> laravel::Result<Envelope> {
    let recipients = email
        .to()
        .iter()
        .chain(email.cc())
        .chain(email.bcc())
        .map(|address| address.email().parse())
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| laravel::Error::msg("A recipient address is invalid for SMTP."))?;
    let from = email
        .from()
        .email()
        .parse()
        .map_err(|_| laravel::Error::msg("The system SMTP sender address is invalid."))?;
    Envelope::new(Some(from), recipients)
        .map_err(|_| laravel::Error::msg("The system SMTP message has no valid recipients."))
}

fn relay_error(error: &lettre::transport::smtp::Error) -> laravel::Error {
    if let Some(code) = error.status() {
        return laravel::Error::msg(format!("The SMTP relay rejected the request (SMTP {code})."));
    }
    laravel::Error::msg("Could not connect to the SMTP relay. Check the host, port, and encryption settings.")
}
