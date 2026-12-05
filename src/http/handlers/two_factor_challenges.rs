use laravel::auth::Auth;
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{ValidRequest, invalid};

use crate::http::handlers::{dashboard, pending_approvals, sessions};
use crate::models::User;
use crate::support::two_factor::{self, PendingChallenge};

#[laravel::input]
#[validate(anyone)]
pub struct TwoFactorChallenge {
    #[validate(max_length(16))]
    code: Option<String>,
    #[validate(max_length(64))]
    recovery_code: Option<String>,
}

pub async fn create(session: Session) -> laravel::Result<Response> {
    if load_pending_challenge(&session).is_none() {
        return Ok(redirect!(sessions::create).into_response());
    }

    Ok(inertia::render("auth/TwoFactorChallenge", ()).into_response())
}

pub async fn store(
    auth: Auth<User>,
    session: Session,
    form: ValidRequest<TwoFactorChallenge>,
) -> laravel::Result<Redirect> {
    let Some(challenge) = load_pending_challenge(&session) else {
        return Ok(redirect!(sessions::create));
    };

    let limit = Limit::per_minute(5);
    let key = format!("two-factor:{}|{}", challenge.user_id, form.request().ip());

    rate_limit::check(&key, limit).await??;

    let Some(mut user) = User::find(challenge.user_id).await? else {
        session.forget(two_factor::CHALLENGE_SESSION_KEY);
        return Ok(redirect!(sessions::create));
    };

    let (Some(secret), Some(confirmed_at)) = (user.two_factor_secret.as_deref(), user.two_factor_confirmed_at) else {
        session.forget(two_factor::CHALLENGE_SESSION_KEY);
        return Ok(redirect!(sessions::create));
    };

    if let Some(recovery_input) = form.recovery_code.as_deref() {
        let matched = user
            .two_factor_recovery_codes
            .as_deref()
            .and_then(|codes| two_factor::consume_recovery_code(codes, recovery_input));

        let Some(remaining) = matched else {
            rate_limit::hit(&key, limit).await?;
            invalid!(recovery_code => "The provided recovery code was invalid.");
        };

        update!(user {
            two_factor_recovery_codes: remaining,
        })
        .await?;
    } else if let Some(code) = form.code.as_deref() {
        if !two_factor::verify_and_consume_code(user.id, &user.email, secret, code).await? {
            rate_limit::hit(&key, limit).await?;
            invalid!(code => "The provided two-factor authentication code was invalid.");
        }
    } else {
        invalid!(code => "Please enter your authentication code.");
    }

    session.forget(two_factor::CHALLENGE_SESSION_KEY);
    rate_limit::clear(&key).await?;

    auth.login(&user).remember(challenge.remember).await?;
    two_factor::mark_verified(&session, user.id, confirmed_at);

    if !user.has_access().await? {
        return Ok(redirect!(pending_approvals::show));
    }

    Ok(Redirect::intended(dashboard::show, ()))
}

fn load_pending_challenge(session: &Session) -> Option<PendingChallenge> {
    let challenge: PendingChallenge = session.get(two_factor::CHALLENGE_SESSION_KEY)?;

    if challenge.expires_at < laravel::now().timestamp().as_second() {
        session.forget(two_factor::CHALLENGE_SESSION_KEY);
        return None;
    }

    Some(challenge)
}
