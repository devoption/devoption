use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{AuthenticationProvider, AuthenticationSetting, TwoFactorPolicy, User};
use crate::support::google;

#[laravel::input]
#[validate(authenticated)]
struct PolicyChanges {
    registration_enabled: bool,
    two_factor_policy: TwoFactorPolicy,
}

#[laravel::input]
#[validate(authenticated)]
struct GoogleChanges {
    enabled: bool,
    #[validate(required, max_length(255))]
    client_id: String,
    #[validate(max_length(512))]
    client_secret: Option<String>,
}

async fn authorize(actor: &User) -> laravel::Result<()> {
    laravel::abort_unless(actor.is_admin().await?, 403)
}

pub async fn edit(Authenticated(actor): Authenticated<User>) -> laravel::Result<Page> {
    authorize(&actor).await?;
    let settings = AuthenticationSetting::current().await?;
    let google = AuthenticationProvider::google().await?;
    Ok(inertia::render(
        "admin/Authentication",
        props! {
            registrationEnabled => settings.registration_enabled,
            twoFactorPolicy => settings.two_factor_policy,
            googleEnabled => google.as_ref().is_some_and(|provider| provider.enabled),
            googleClientId => google.as_ref().map(|provider| provider.client_id.as_str()),
            googleSecretSaved => google.is_some(),
            googleCallbackUrl => google::callback_url(),
        },
    ))
}

pub async fn update(Authenticated(actor): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    authorize(&actor).await?;
    let form: PolicyChanges = request.validate().await?;
    let mut settings = AuthenticationSetting::current().await?;
    update!(settings {
        registration_enabled: form.registration_enabled,
        two_factor_policy: form.two_factor_policy,
    })
    .await?;
    inertia::flash("toast", "Authentication policy saved.")?;
    Ok(Redirect::to("/admin/auth"))
}

pub async fn update_google(Authenticated(actor): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    authorize(&actor).await?;
    let form: GoogleChanges = request.validate().await?;
    let client_id = form.client_id.trim();
    if client_id.is_empty() || client_id.chars().any(char::is_whitespace) {
        invalid!(client_id => "Enter your Google OAuth client ID.");
    }
    let secret = form
        .client_secret
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    if let Some(mut provider) = AuthenticationProvider::google().await? {
        if let Some(secret) = secret {
            update!(provider {
                enabled: form.enabled,
                client_id,
                client_secret: secret
            })
            .await?;
        } else {
            if provider.client_id != client_id {
                invalid!(client_secret => "Provide the client secret that belongs to the new client ID.");
            }
            update!(provider { enabled: form.enabled }).await?;
        }
    } else {
        let Some(secret) = secret else {
            invalid!(client_secret => "Enter your Google OAuth client secret.");
        };
        create!(AuthenticationProvider {
            provider: "google",
            enabled: form.enabled,
            client_id,
            client_secret: secret,
        })
        .await?;
    }
    inertia::flash("toast", "Google sign-in settings saved.")?;
    Ok(Redirect::to("/admin/auth"))
}
