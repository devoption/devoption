use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;

use crate::http::handlers::dashboard;
use crate::models::User;

pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Response> {
    if user.has_access().await? {
        return Ok(redirect!(dashboard::show).into_response());
    }

    Ok(inertia::render("auth/PendingApproval", ()).into_response())
}
