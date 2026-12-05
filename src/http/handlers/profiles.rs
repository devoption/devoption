use laravel::auth::{Auth, Authenticated};
use laravel::hash::Password;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::storage;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::http::handlers::personal_access_tokens::NEW_TOKEN_FLASH_KEY;
use crate::models::{
    AuthenticationProvider, AuthenticationSetting, ExternalIdentity, PersonalAccessToken, SshKey, User,
};
use crate::support::two_factor;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TwoFactorState {
    enabled: bool,
    required: bool,
    pending: bool,
    qr_code: Option<String>,
    secret_key: Option<String>,
    recovery_codes: Option<Vec<String>>,
    recovery_codes_remaining: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SshKeyRow {
    id: u64,
    title: String,
    algorithm: String,
    fingerprint: String,
    last_used_at: Option<String>,
    created_at: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PersonalAccessTokenRow {
    id: u64,
    name: String,
    token_prefix: String,
    scopes: Vec<&'static str>,
    expired: bool,
    expires_at: Option<String>,
    last_used_at: Option<String>,
    created_at: String,
}

#[laravel::input(fills = User)]
#[validate(authenticated)]
pub struct UpdateProfile {
    #[validate(required, max_length(255))]
    first_name: String,
    #[validate(required, max_length(255))]
    last_name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email, ignore = user))]
    email: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct DeleteAccount {
    #[validate(required, current_password)]
    #[allow(dead_code)]
    password: Password,
}

pub async fn edit(session: Session, Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let enabled = user.has_two_factor_enabled();
    let required = AuthenticationSetting::current()
        .await?
        .requires_two_factor(&user)
        .await?;
    let pending = user.has_pending_two_factor();
    let (qr_code, secret_key) = if pending {
        let secret = user.two_factor_secret.as_deref().cloned();
        let qr = match secret.as_deref() {
            Some(value) => Some(two_factor::qr_code_data_uri(&user.email, value)?),
            None => None,
        };
        (qr, secret)
    } else {
        (None, None)
    };
    let recovery_codes: Option<Vec<String>> = session.get(two_factor::RECOVERY_CODES_FLASH_KEY);
    let recovery_codes_remaining = user.two_factor_recovery_codes.as_deref().map_or(0, Vec::len);

    let two_factor = TwoFactorState {
        enabled,
        required,
        pending,
        qr_code,
        secret_key,
        recovery_codes,
        recovery_codes_remaining,
    };

    let ssh_keys: Vec<SshKeyRow> = SshKey::query()
        .filter(SshKey::user_id.eq(user.id))
        .order_by(SshKey::created_at.desc())
        .get()
        .await?
        .into_iter()
        .map(|key| SshKeyRow {
            id: key.id,
            title: key.title,
            algorithm: key.algorithm,
            fingerprint: key.fingerprint,
            last_used_at: key.last_used_at.map(|ts| ts.to_string()),
            created_at: key.created_at.to_string(),
        })
        .collect();

    let personal_access_tokens: Vec<PersonalAccessTokenRow> = PersonalAccessToken::query()
        .filter(PersonalAccessToken::user_id.eq(user.id))
        .order_by(PersonalAccessToken::created_at.desc())
        .get()
        .await?
        .into_iter()
        .map(|token| {
            let expired = token.is_expired();
            let scopes = token.scopes.iter().map(|scope| scope.label()).collect();
            PersonalAccessTokenRow {
                id: token.id,
                name: token.name,
                token_prefix: token.token_prefix,
                scopes,
                expired,
                expires_at: token.expires_at.map(|ts| ts.to_string()),
                last_used_at: token.last_used_at.map(|ts| ts.to_string()),
                created_at: token.created_at.to_string(),
            }
        })
        .collect();

    let new_token: Option<String> = session.get(NEW_TOKEN_FLASH_KEY);
    let google_enabled = AuthenticationProvider::google()
        .await?
        .is_some_and(|provider| provider.enabled);
    let google_connected = ExternalIdentity::query()
        .filter(ExternalIdentity::user_id.eq(user.id) & ExternalIdentity::provider.eq("google"))
        .exists()
        .await?;

    Ok(inertia::render(
        "settings/Profile",
        props! {
            twoFactor => two_factor,
            sshKeys => ssh_keys,
            personalAccessTokens => personal_access_tokens,
            newToken => new_token,
            googleEnabled => google_enabled,
            googleConnected => google_connected,
        },
    ))
}

pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<UpdateProfile>,
) -> laravel::Result<Redirect> {
    let email_changed = user.email != form.email;

    if email_changed {
        update!(user {
            email_verified_at: None::<Timestamp>,
            ..form
        })
        .await?;
    } else {
        update!(user { ..form }).await?;
    }

    inertia::flash("toast", "Profile updated.")?;

    Ok(Redirect::back())
}

pub async fn destroy(
    auth: Auth<User>,
    inertia: Inertia,
    Authenticated(user): Authenticated<User>,
    Valid(_form): Valid<DeleteAccount>,
) -> laravel::Result<Redirect> {
    let avatar_path = user.avatar_path.clone();

    auth.logout().await?;
    inertia.clear_history();

    user.delete().await?;

    if let Some(path) = avatar_path {
        storage::disk("public")?.delete(&path).await?;
    }

    Ok(Redirect::to("/"))
}
