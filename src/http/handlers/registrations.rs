use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{self, Page};
use laravel::model::create;
use laravel::prelude::*;

use crate::http::handlers::pending_approvals;
use crate::models::{AuthenticationSetting, User};

#[laravel::input(fills = User)]
#[validate(anyone)]
pub struct Register {
    #[validate(required, max_length(255))]
    first_name: String,
    #[validate(required, max_length(255))]
    last_name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email))]
    email: String,
    #[validate(required, password, confirmed)]
    password: Password,
}

pub async fn create() -> laravel::Result<Page> {
    laravel::abort_unless(AuthenticationSetting::current().await?.registration_enabled, 404)?;
    Ok(inertia::render("auth/Register", ()))
}

pub async fn store(auth: Auth<User>, request: Request) -> laravel::Result<Redirect> {
    laravel::abort_unless(AuthenticationSetting::current().await?.registration_enabled, 404)?;
    let form: Register = request.validate().await?;
    let user = create!(User { ..form }).await?;

    auth.login(&user).await?;

    Ok(redirect!(pending_approvals::show))
}
