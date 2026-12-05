use laravel::auth::Auth;
use laravel::http::{Method, Next, middleware};
use laravel::prelude::*;

use crate::http::handlers::pending_approvals;
use crate::models::{AuthenticationSetting, Permission, SupportImpersonation, User};
use crate::support::impersonation::{END_PATH, REMEMBER_COOKIE, SESSION_KEY, SupportSession};
use crate::support::two_factor::VERIFIED_SESSION_KEY;

#[middleware]
pub async fn restrict_impersonation(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    let session = request.session()?;
    let Some(active) = session.get::<SupportSession>(SESSION_KEY) else {
        return Ok(next.run(request).await);
    };

    let record = SupportImpersonation::find(active.id).await?;
    let mut reason = None;
    if let Some(record) = record.filter(|record| record.ended_at.is_none()) {
        if record.expires_at <= laravel::now().timestamp() {
            reason = Some("expired");
        } else if active.administrator(&record).await?.is_none() {
            reason = Some("revoked");
        } else {
            let allowed = match auth.user().await? {
                Some(user) => user.id == record.target_id && user.can_be_impersonated().await?,
                None => false,
            };
            if !allowed {
                reason = Some("invalidated");
            }
        }
        if let Some(reason) = reason {
            record.end(reason).await?;
        }
    } else {
        reason = Some("invalidated");
    }

    if reason.is_some() {
        session.invalidate()?;
        laravel::inertia::clear_history()?;
        return Ok(Redirect::to("/login").without_cookie(REMEMBER_COOKIE).into_response());
    }

    let path = request.path().trim_end_matches('/');
    if request.method() == Method::POST && matches!(path, END_PATH | "/logout") {
        return Ok(next.run(request).await);
    }
    laravel::abort_unless(matches!(*request.method(), Method::GET | Method::HEAD), 403)?;
    let area = path.trim_start_matches('/').split('/').next();
    laravel::abort_unless(!matches!(area, Some("admin" | "settings")), 403)?;
    if path.is_empty() {
        return Ok(Redirect::to("/dashboard").into_response());
    }
    Ok(next.run(request).await)
}

#[middleware]
pub async fn ensure_approved(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    if let Some(user) = auth.user().await?
        && let Some(redirect) = workspace_access(&user, &request).await?
    {
        return Ok(redirect.into_response());
    }

    Ok(next.run(request).await)
}

pub async fn workspace_access(user: &User, request: &Request) -> laravel::Result<Option<Redirect>> {
    if !user.has_access().await? {
        return Ok(Some(redirect!(pending_approvals::show)));
    }
    let session = request.session()?;
    if session.get::<SupportSession>(SESSION_KEY).is_some()
        || !AuthenticationSetting::current()
            .await?
            .requires_two_factor(user)
            .await?
    {
        return Ok(None);
    }
    if user.has_two_factor_enabled() {
        let confirmed = user
            .two_factor_confirmed_at
            .map(|timestamp| (user.id, timestamp.as_second()));
        if session.get::<(u64, i64)>(VERIFIED_SESSION_KEY) == confirmed {
            return Ok(None);
        }
        session.invalidate()?;
        laravel::inertia::clear_history()?;
        return Ok(Some(
            Redirect::to("/login")
                .without_cookie(REMEMBER_COOKIE)
                .with("status", "Sign in again to verify your two-factor code."),
        ));
    }
    let enrolling = matches!(
        (request.method(), request.path()),
        (&Method::GET, "/settings/profile")
            | (&Method::POST, "/settings/two-factor" | "/settings/two-factor/confirm")
            | (&Method::DELETE, "/settings/two-factor/confirm")
    );
    Ok((!enrolling).then(|| Redirect::to("/settings/profile#two-factor")))
}

#[middleware]
pub async fn ensure_admin(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    let allowed = match auth.user().await? {
        Some(user) => user.has_permission(Permission::AccessAdmin).await?,
        None => false,
    };

    laravel::abort_unless(allowed, 403)?;

    Ok(next.run(request).await)
}
