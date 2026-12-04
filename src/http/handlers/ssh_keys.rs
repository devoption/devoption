use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{SshKey, User};

#[laravel::input]
#[validate(authenticated)]
pub struct StoreSshKey {
    #[validate(required, max_length(100))]
    title: String,
    #[validate(required, max_length(4096))]
    public_key: String,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<StoreSshKey>,
) -> laravel::Result<Redirect> {
    let parsed = match SshKey::parse_openssh(&form.public_key) {
        Ok(parsed) => parsed,
        Err(message) => invalid!(public_key => message),
    };

    if SshKey::find_by_fingerprint(&parsed.fingerprint).await?.is_some() {
        invalid!(public_key => "This SSH public key is already registered on DevOption.");
    }

    let title = form.title.trim().to_owned();
    create!(SshKey {
        user_id: user.id,
        title: &title,
        algorithm: &parsed.algorithm,
        public_key: &parsed.public_key,
        fingerprint: &parsed.fingerprint,
    })
    .await?;

    inertia::flash("toast", format!("Added SSH key {title}."))?;

    Ok(Redirect::back())
}

pub async fn destroy(Authenticated(user): Authenticated<User>, ssh_key: SshKey) -> laravel::Result<Redirect> {
    if ssh_key.user_id != user.id {
        laravel::abort!(404);
    }

    let title = ssh_key.title.clone();
    ssh_key.delete().await?;

    inertia::flash("toast", format!("Removed SSH key {title}."))?;

    Ok(Redirect::back())
}
