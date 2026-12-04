use laravel::auth::Authenticated;
use laravel::hash::Password;
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;

use crate::models::User;
use crate::support::two_factor;

#[laravel::input]
#[validate(authenticated)]
pub struct RegenerateRecoveryCodes {
    #[validate(required, current_password)]
    #[allow(dead_code)]
    password: Password,
}

pub async fn store(
    session: Session,
    Authenticated(mut user): Authenticated<User>,
    Valid(_form): Valid<RegenerateRecoveryCodes>,
) -> laravel::Result<Redirect> {
    if !user.has_two_factor_enabled() {
        return Ok(Redirect::back());
    }

    let codes = two_factor::generate_recovery_codes();

    update!(user {
        two_factor_recovery_codes: codes.clone(),
    })
    .await?;

    session.flash(two_factor::RECOVERY_CODES_FLASH_KEY, &codes);
    inertia::flash("toast", "Recovery codes regenerated.")?;

    Ok(Redirect::back())
}
