use crate::support::system_mail;
use laravel::auth::Passwords;
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::ValidRequest;

use crate::http::handlers::sessions;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct ForgotPassword {
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct ResetPassword {
    #[validate(required)]
    token: String,
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
    #[validate(required, password, confirmed)]
    password: Password,
}

#[laravel::query]
pub struct ResetLink {
    #[default]
    email: String,
}

pub async fn create() -> Page {
    inertia::render("auth/ForgotPassword", ())
}

pub async fn store(passwords: Passwords<User>, form: ValidRequest<ForgotPassword>) -> laravel::Result<Redirect> {
    let limit = Limit::per_minute(5);
    let key = format!("forgot-password:{}", form.request().ip());

    rate_limit::check(&key, limit).await??;
    rate_limit::hit(&key, limit).await?;

    system_mail::password_setup(&passwords, &form.email).await?;

    Ok(Redirect::back().with(
        "status",
        "If that email has an account, we've sent a password reset link.",
    ))
}

#[laravel::auth::page(reset_password)]
pub async fn edit(
    passwords: Passwords<User>,
    Params(token): Params<String>,
    Query(ResetLink { email }): Query<ResetLink>,
) -> laravel::Result<Page> {
    let expired = passwords.validate(&email, &token).await?.is_none();

    Ok(inertia::render("auth/ResetPassword", props! { token, email, expired }))
}

pub async fn update(passwords: Passwords<User>, Valid(form): Valid<ResetPassword>) -> laravel::Result<Redirect> {
    passwords.reset(&form.email, &form.token, &form.password).await?;

    Ok(redirect!(sessions::create).with("status", "Your password has been reset."))
}
