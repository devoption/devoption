use laravel::console::{Console, command};
use laravel::model::update;

use crate::models::{Role, User};

/// Approve a user and assign the Admin role by email address.
#[command("user:make-admin")]
pub async fn make_admin(
    /// The email address of the user to promote.
    email: String,
    console: &mut Console,
) -> laravel::Result<u8> {
    let normalized = email.trim().to_lowercase();

    let Some(mut user) = User::first_where(User::email.eq(normalized.as_str())).await? else {
        console.error(format!("No user found with email `{normalized}`."));
        return Ok(1);
    };

    if user.approved_at.is_none() {
        update!(user {
            approved_at: laravel::now(),
        })
        .await?;
    }

    let admin_role = Role::find_or_create_system(Role::ADMIN).await?;
    if !user.has_role(Role::ADMIN).await? {
        user.roles().attach(&admin_role).await?;
    }

    console.success(format!(
        "{} ({}) is now approved with the Admin role.",
        user.name(),
        user.email
    ));

    Ok(0)
}
