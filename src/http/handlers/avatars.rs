use laravel::auth::Authenticated;
use laravel::http::UploadedFile;
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;
use laravel::storage;

use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct StoreAvatar {
    #[validate(required, image, max_kilobytes(2048))]
    avatar: UploadedFile,
}

pub async fn store(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<StoreAvatar>,
) -> laravel::Result<Redirect> {
    let previous = user.avatar_path.clone();
    let path = form.avatar.store("avatars").disk("public").await?;

    update!(user { avatar_path: path }).await?;

    if let Some(old_path) = previous {
        storage::disk("public")?.delete(&old_path).await?;
    }

    inertia::flash("toast", "Avatar updated.")?;

    Ok(Redirect::back())
}

pub async fn destroy(Authenticated(mut user): Authenticated<User>) -> laravel::Result<Redirect> {
    let previous = user.avatar_path.clone();

    if previous.is_some() {
        update!(user {
            avatar_path: None::<String>,
        })
        .await?;

        if let Some(old_path) = previous {
            storage::disk("public")?.delete(&old_path).await?;
        }
    }

    inertia::flash("toast", "Avatar removed.")?;

    Ok(Redirect::back())
}
