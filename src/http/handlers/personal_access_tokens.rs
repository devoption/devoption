use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use crate::models::{PersonalAccessToken, TokenScope, User};

pub const NEW_TOKEN_FLASH_KEY: &str = "personal_access_token_plaintext";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum TokenAccessLevel {
    Read,
    CargoRead,
    #[default]
    Write,
}

#[laravel::input]
#[validate(authenticated)]
pub struct StorePersonalAccessToken {
    #[validate(required, max_length(100))]
    name: String,
    #[serde(default)]
    access: TokenAccessLevel,
    #[validate(min_value(1), max_value(3650))]
    expires_in_days: Option<i64>,
}

pub async fn store(
    session: Session,
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<StorePersonalAccessToken>,
) -> laravel::Result<Redirect> {
    let scopes = match form.access {
        TokenAccessLevel::CargoRead => vec![TokenScope::CargoRead],
        TokenAccessLevel::Read => vec![TokenScope::GitRead],
        TokenAccessLevel::Write => vec![TokenScope::GitRead, TokenScope::GitWrite],
    };

    let expires_at = form
        .expires_in_days
        .map(|days| laravel::now().plus(days.days()).timestamp());

    let (token, plaintext) = PersonalAccessToken::issue(&user, &form.name, scopes, expires_at).await?;

    session.flash(NEW_TOKEN_FLASH_KEY, plaintext);
    inertia::flash("toast", format!("Created personal access token {}.", token.name))?;

    Ok(Redirect::back())
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    personal_access_token: PersonalAccessToken,
) -> laravel::Result<Redirect> {
    if personal_access_token.user_id != user.id {
        laravel::abort!(404);
    }

    let name = personal_access_token.name.clone();
    personal_access_token.delete().await?;

    inertia::flash("toast", format!("Revoked token {name}."))?;

    Ok(Redirect::back())
}
