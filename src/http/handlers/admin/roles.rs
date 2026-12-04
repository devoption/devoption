use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{self, Page, props};

use crate::http::handlers::admin::{all_permissions, load_role_summaries};
use crate::models::{AdminPolicy, User};

pub async fn index(Authenticated(actor): Authenticated<User>) -> laravel::Result<Page> {
    actor.authorize(AdminPolicy::view_dashboard, ()).await?;

    let roles = load_role_summaries().await?;
    let permissions = all_permissions();

    Ok(inertia::render(
        "admin/Roles",
        props! {
            roles,
            permissions,
        },
    ))
}
