use laravel::auth::Authenticated;
use laravel::hash::Password;
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::models::User;
use crate::support::two_factor;

#[laravel::input]
#[validate(authenticated)]
pub struct ConfirmPassword {
    #[validate(required, current_password)]
    #[allow(dead_code)]
    password: Password,
}

pub async fn store(
    Authenticated(mut user): Authenticated<User>,
    Valid(_form): Valid<ConfirmPassword>,
) -> laravel::Result<Redirect> {
    let secret = two_factor::generate_secret();
    let recovery_codes = two_factor::generate_recovery_codes();

    update!(user {
        two_factor_secret: secret,
        two_factor_recovery_codes: recovery_codes,
        two_factor_confirmed_at: None::<Timestamp>,
    })
    .await?;

    Ok(Redirect::back())
}

pub async fn destroy(
    Authenticated(mut user): Authenticated<User>,
    Valid(_form): Valid<ConfirmPassword>,
) -> laravel::Result<Redirect> {
    update!(user {
        two_factor_secret: None::<String>,
        two_factor_recovery_codes: None::<Vec<String>>,
        two_factor_confirmed_at: None::<Timestamp>,
    })
    .await?;

    inertia::flash("toast", "Two-factor authentication disabled.")?;

    Ok(Redirect::back())
}
