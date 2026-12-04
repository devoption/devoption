use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{self, Page, props};

use crate::http::handlers::admin::{load_role_summaries, load_stats, serialize_users};
use crate::models::{AdminPolicy, User};

pub async fn show(Authenticated(actor): Authenticated<User>) -> laravel::Result<Page> {
    actor.authorize(AdminPolicy::view_dashboard, ()).await?;

    let roles = load_role_summaries().await?;
    let stats = load_stats(roles.len()).await?;

    let pending_loaded = User::query()
        .with(User::roles)
        .filter(User::approved_at.is_null())
        .order_by(User::created_at.desc())
        .limit(10)
        .get()
        .await?;

    let recent_loaded = User::query()
        .with(User::roles)
        .order_by(User::created_at.desc())
        .limit(8)
        .get()
        .await?;

    let pending_users = serialize_users(actor.id, pending_loaded).await?;
    let recent_users = serialize_users(actor.id, recent_loaded).await?;

    Ok(inertia::render(
        "admin/Overview",
        props! {
            stats,
            pendingUsers => pending_users,
            recentUsers => recent_users,
            roles,
        },
    ))
}
