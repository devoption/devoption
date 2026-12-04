use laravel::auth::Auth;
use laravel::http::{Next, middleware};
use laravel::prelude::*;

use crate::http::handlers::pending_approvals;
use crate::models::{Permission, User};

#[middleware]
pub async fn ensure_approved(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    if let Some(user) = auth.user().await?
        && !user.has_access().await?
    {
        return Ok(redirect!(pending_approvals::show).into_response());
    }

    Ok(next.run(request).await)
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
