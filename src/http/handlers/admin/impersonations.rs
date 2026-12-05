use std::time::Duration;

use laravel::auth::{Auth, Authenticated};
use laravel::config::session::Driver;
use laravel::inertia::Inertia;
use laravel::model::create;
use laravel::prelude::*;

use crate::models::{AdminPolicy, SupportImpersonation, User};
use crate::support::impersonation::{REMEMBER_COOKIE, SESSION_KEY, SupportSession};
use crate::support::two_factor::VERIFIED_SESSION_KEY;

pub async fn store(
    Authenticated(actor): Authenticated<User>,
    target: User,
    auth: Auth<User>,
    session: Session,
    inertia: Inertia,
    request: Request,
) -> laravel::Result<Redirect> {
    actor.authorize(AdminPolicy::impersonate, ()).await?;
    laravel::abort_unless(
        session.get::<SupportSession>(SESSION_KEY).is_none()
            && !matches!(laravel::config().session.driver, Driver::Cookie)
            && actor.id != target.id
            && target.can_be_impersonated().await?,
        403,
    )?;

    let expires_at = laravel::now().timestamp().checked_add(Duration::from_secs(30 * 60))?;
    let record = create!(SupportImpersonation {
        administrator_id: actor.id,
        target_id: target.id,
        expires_at
    })
    .await?;

    let verified_two_factor = session.get(VERIFIED_SESSION_KEY);
    session.invalidate()?;
    auth.login(&target).await?;
    session.put(
        SESSION_KEY,
        SupportSession::new(record.id, &actor, request.uri().query(), verified_two_factor),
    );
    inertia.clear_history();

    Ok(Redirect::to("/dashboard").without_cookie(REMEMBER_COOKIE))
}

pub async fn destroy(auth: Auth<User>, session: Session, inertia: Inertia) -> laravel::Result<Redirect> {
    let active = session.get::<SupportSession>(SESSION_KEY).or_abort(403)?;
    let record = SupportImpersonation::find(active.id).await?.or_abort(403)?;
    let current = auth.user().await?.or_abort(403)?;
    laravel::abort_unless(record.target_id == current.id && record.ended_at.is_none(), 403)?;

    let administrator = active.administrator(&record).await?;
    let restored = administrator.is_some() && record.expires_at > laravel::now().timestamp();
    let ended = record.end(if restored { "returned" } else { "invalidated" }).await?;
    session.invalidate()?;
    inertia.clear_history();
    if restored
        && ended
        && let Some(administrator) = administrator
    {
        auth.login(&administrator).await?;
        if let Some(verified) = active.verified_two_factor {
            session.put(VERIFIED_SESSION_KEY, verified);
        }
        return Ok(Redirect::to(active.users_url()).without_cookie(REMEMBER_COOKIE));
    }

    Ok(Redirect::to("/login").without_cookie(REMEMBER_COOKIE))
}
