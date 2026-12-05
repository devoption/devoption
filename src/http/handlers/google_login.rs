use laravel::auth::{Auth, Authenticated};
use laravel::inertia;
use laravel::model::create;
use laravel::prelude::*;
use subtle::ConstantTimeEq;

use crate::http::handlers::sessions;
use crate::http::middleware::workspace_access;
use crate::models::{AuthenticationProvider, ExternalIdentity, User};
use crate::support::google::{self, GoogleAttempt, PENDING};

#[laravel::query]
pub struct GoogleCallback {
    state: Option<String>,
    code: Option<String>,
}

pub async fn redirect(session: Session) -> laravel::Result<Redirect> {
    Ok(Redirect::to(start(&session, None).await?))
}

pub async fn connect(Authenticated(user): Authenticated<User>, session: Session) -> laravel::Result<impl IntoResponse> {
    inertia::location(start(&session, Some(user.id)).await?)
}

async fn start(session: &Session, link_user_id: Option<u64>) -> laravel::Result<String> {
    let provider = AuthenticationProvider::google()
        .await?
        .filter(|provider| provider.enabled)
        .or_abort(404)?;
    let attempt = GoogleAttempt::new(&provider, link_user_id);
    let url = attempt.authorization_url(&provider);
    session.put(PENDING, attempt);
    Ok(url)
}

pub async fn callback(
    auth: Auth<User>,
    session: Session,
    Query(form): Query<GoogleCallback>,
    request: Request,
) -> laravel::Result<Redirect> {
    let Some(attempt) = session.pull::<GoogleAttempt>(PENDING) else {
        return Ok(Redirect::to("/login").with("status", "Start Google sign-in again."));
    };
    let fail = |message: &'static str| -> laravel::Result<Redirect> {
        if attempt.link_user_id.is_some() {
            inertia::flash("toast", message)?;
            Ok(Redirect::to("/settings/profile"))
        } else {
            Ok(Redirect::to("/login").with("status", message))
        }
    };
    let Some(code) = form.code.filter(|code| !code.is_empty() && code.len() <= 2048) else {
        return fail("Google sign-in was cancelled or could not be completed.");
    };
    if attempt.expires_at <= laravel::now().timestamp().as_second()
        || !form
            .state
            .is_some_and(|state| bool::from(state.as_bytes().ct_eq(attempt.state.as_bytes())))
    {
        return fail("The Google sign-in request expired or did not match. Try again.");
    }
    let actor = auth.user().await?;
    if actor.as_ref().map(|user| user.id) != attempt.link_user_id {
        return fail("Your DevOption session changed. Start again.");
    }
    if let Some(user) = &actor
        && let Some(redirect) = workspace_access(user, &request).await?
    {
        return Ok(redirect);
    }
    let Some(provider) = AuthenticationProvider::google()
        .await?
        .filter(|provider| attempt.applies_to(provider))
    else {
        return fail("Google sign-in is not available. Try a different sign-in method.");
    };
    let identity = match google::identity(&provider, &attempt, &code).await {
        Ok(identity) if !identity.sub.is_empty() && identity.sub.len() <= 255 => identity,
        _ => return fail("Google could not confirm your identity. Try again."),
    };
    if !AuthenticationProvider::google()
        .await?
        .is_some_and(|provider| attempt.applies_to(&provider))
    {
        return fail("Google sign-in settings changed. Start again.");
    }
    let linked = ExternalIdentity::first_where(
        ExternalIdentity::provider.eq("google") & ExternalIdentity::subject.eq(&identity.sub),
    )
    .await?;
    if let Some(user) = actor {
        if identity.email_verified != Some(true)
            || !identity
                .email
                .is_some_and(|email| email.eq_ignore_ascii_case(&user.email))
        {
            return fail("Use a Google account with the same verified email as your DevOption account.");
        }
        if let Some(linked) = linked {
            if linked.user_id != user.id {
                return fail("This Google account is already connected to a different DevOption account.");
            }
        } else {
            if ExternalIdentity::query()
                .filter(ExternalIdentity::provider.eq("google") & ExternalIdentity::user_id.eq(user.id))
                .exists()
                .await?
            {
                return fail("Disconnect your current Google account before linking a different one.");
            }
            create!(ExternalIdentity {
                provider: "google",
                subject: &identity.sub,
                user_id: user.id
            })
            .await?;
        }
        inertia::flash("toast", "Google account connected. You can now use it to sign in.")?;
        return Ok(Redirect::to("/settings/profile"));
    }
    let Some(user) = (match linked {
        Some(identity) => User::find(identity.user_id).await?,
        None => None,
    }) else {
        return fail("Sign in with your DevOption password first, then connect Google in Profile Settings.");
    };
    sessions::complete_primary_auth(auth, session, user, false).await
}

pub async fn disconnect(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    if let Some(identity) =
        ExternalIdentity::first_where(ExternalIdentity::provider.eq("google") & ExternalIdentity::user_id.eq(user.id))
            .await?
    {
        identity.delete().await?;
    }
    inertia::flash("toast", "Google account disconnected.")?;
    Ok(Redirect::to("/settings/profile"))
}
