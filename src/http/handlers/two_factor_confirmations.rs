use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::User;
use crate::support::two_factor;

#[laravel::input]
#[validate(authenticated)]
pub struct ConfirmTwoFactor {
    #[validate(required, max_length(16))]
    code: String,
}

pub async fn store(
    session: Session,
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<ConfirmTwoFactor>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(!user.has_two_factor_enabled(), 403)?;
    let Some(secret) = user.two_factor_secret.as_deref() else {
        invalid!(code => "Two-factor setup has not been started.");
    };

    if !two_factor::verify_and_consume_code(user.id, &user.email, secret, &form.code).await? {
        invalid!(code => "The provided two-factor authentication code was invalid.");
    }

    let confirmed_at = laravel::now().timestamp();
    update!(user {
        two_factor_confirmed_at: confirmed_at,
    })
    .await?;

    two_factor::mark_verified(&session, user.id, confirmed_at);

    if let Some(codes) = user.two_factor_recovery_codes.as_deref() {
        session.flash(two_factor::RECOVERY_CODES_FLASH_KEY, codes);
    }

    inertia::flash("toast", "Two-factor authentication enabled.")?;

    Ok(Redirect::back())
}

pub async fn destroy(Authenticated(mut user): Authenticated<User>) -> laravel::Result<Redirect> {
    if user.has_pending_two_factor() {
        update!(user {
            two_factor_secret: None::<String>,
            two_factor_recovery_codes: None::<Vec<String>>,
        })
        .await?;
    }

    Ok(Redirect::back())
}
