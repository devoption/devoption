use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{ValidRequest, invalid};

use crate::http::handlers::{dashboard, pending_approvals, two_factor_challenges};
use crate::models::{AuthenticationProvider, AuthenticationSetting, User};
use crate::support::impersonation::{self, REMEMBER_COOKIE, SESSION_KEY, SupportSession};
use crate::support::two_factor::{self, PendingChallenge};

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
    #[validate(required)]
    password: Password,
    #[serde(default)]
    remember: bool,
}

#[laravel::auth::page(login)]
pub async fn create(session: Session) -> laravel::Result<Page> {
    session.forget(two_factor::CHALLENGE_SESSION_KEY);

    let settings = AuthenticationSetting::current().await?;
    let google = AuthenticationProvider::google()
        .await?
        .is_some_and(|provider| provider.enabled);
    Ok(inertia::render(
        "auth/Login",
        props! {
            registrationEnabled => settings.registration_enabled, googleEnabled => google,
        },
    ))
}

pub async fn store(auth: Auth<User>, session: Session, login: ValidRequest<Login>) -> laravel::Result<Redirect> {
    let limit = Limit::per_minute(5);
    let key = format!("login:{}|{}", login.email, login.request().ip());

    rate_limit::check(&key, limit).await??;

    let Some(user) = auth.validate(&login.email, &login.password).await? else {
        rate_limit::hit(&key, limit).await?;
        invalid!(email => "These credentials do not match our records.");
    };

    rate_limit::clear(&key).await?;

    complete_primary_auth(auth, session, user, login.remember).await
}

pub async fn complete_primary_auth(
    auth: Auth<User>,
    session: Session,
    user: User,
    remember: bool,
) -> laravel::Result<Redirect> {
    session.forget(two_factor::VERIFIED_SESSION_KEY);
    if user.has_two_factor_enabled() {
        session.put(
            two_factor::CHALLENGE_SESSION_KEY,
            PendingChallenge {
                user_id: user.id,
                remember,
                expires_at: laravel::now().timestamp().as_second() + 300,
            },
        );

        return Ok(redirect!(two_factor_challenges::create));
    }

    auth.login(&user).remember(remember).await?;

    if !user.has_access().await? {
        return Ok(redirect!(pending_approvals::show));
    }

    Ok(Redirect::intended(dashboard::show, ()))
}

pub async fn destroy(auth: Auth<User>, session: Session, inertia: Inertia) -> laravel::Result<Redirect> {
    if session.get::<SupportSession>(SESSION_KEY).is_some() {
        impersonation::finish(&session, "signed_out").await?;
        inertia.clear_history();
        return Ok(Redirect::to("/login").without_cookie(REMEMBER_COOKIE));
    }
    auth.logout().await?;

    inertia.clear_history();

    Ok(Redirect::to("/"))
}
