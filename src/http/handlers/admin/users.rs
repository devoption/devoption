use crate::support::system_mail;
use std::collections::BTreeSet;

use laravel::auth::{Authenticated, Passwords};
use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::storage;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};

use crate::http::handlers::admin::{load_role_summaries, load_stats, serialize_users};
use crate::models::{Role, User, UserPolicy};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum StatusFilter {
    #[default]
    All,
    Pending,
    Approved,
}

#[laravel::query]
pub struct UserFilters {
    #[default]
    search: String,
    #[default]
    status: StatusFilter,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ActiveFilters {
    search: String,
    status: StatusFilter,
}

#[laravel::input]
#[validate(authenticated)]
struct NewUser {
    #[validate(required, max_length(255))]
    first_name: String,
    #[validate(required, max_length(255))]
    last_name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email))]
    email: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct UpdateUserAccess {
    #[serde(default)]
    approved: bool,
    #[serde(default)]
    role_ids: Vec<u64>,
}

pub async fn index(
    Authenticated(actor): Authenticated<User>,
    Query(filters): Query<UserFilters>,
) -> laravel::Result<Page> {
    actor.authorize(UserPolicy::view_any, ()).await?;
    let can_impersonate = actor.is_admin().await?;

    let search = filters.search.trim().to_owned();
    let roles = load_role_summaries().await?;
    let stats = load_stats(roles.len()).await?;

    let mut users_query = User::query().with(User::roles).order_by(User::created_at.desc());

    match filters.status {
        StatusFilter::All => {}
        StatusFilter::Pending => {
            users_query = users_query.filter(User::approved_at.is_null());
        }
        StatusFilter::Approved => {
            users_query = users_query.filter(User::approved_at.is_not_null());
        }
    }

    if !search.is_empty() {
        users_query = users_query.filter(
            User::first_name.contains(search.as_str())
                | User::last_name.contains(search.as_str())
                | User::email.contains(search.as_str()),
        );
    }

    let mut loaded_users = users_query.get().await?;
    // Show pending accounts first while keeping newest-first within each group.
    loaded_users.sort_by_key(|user| user.is_approved());

    let users = serialize_users(actor.id, loaded_users).await?;
    let active_filters = ActiveFilters {
        search,
        status: filters.status,
    };

    Ok(inertia::render(
        "admin/Users",
        props! {
            stats,
            filters => active_filters,
            users,
            roles,
            canImpersonate => can_impersonate,
        },
    ))
}

pub async fn create(Authenticated(actor): Authenticated<User>) -> laravel::Result<Page> {
    actor.authorize(UserPolicy::create, ()).await?;
    Ok(inertia::render("admin/CreateUser", ()))
}

pub async fn store(
    Authenticated(actor): Authenticated<User>,
    passwords: Passwords<User>,
    request: Request,
) -> laravel::Result<Redirect> {
    actor.authorize(UserPolicy::create, ()).await?;
    let form: NewUser = request.validate().await?;

    let user = db::transaction(async |_| {
        let member = Role::find_or_create_system(Role::MEMBER).await?;
        let password = laravel::str::random(48);
        let user = create!(User {
            first_name: &form.first_name,
            last_name: &form.last_name,
            email: &form.email,
            password: password.as_str(),
            approved_at: laravel::now(),
        })
        .await?;
        user.roles().attach(&member).await?;
        Ok(user)
    })
    .await?;

    let name = user.name();
    let message = if system_mail::password_setup(&passwords, &user.email).await.is_ok() {
        format!("Created {name} as a Member. Password setup email queued.")
    } else {
        tracing::warn!(user_id = user.id, "Could not queue the new user's password setup email");
        format!("Created {name}, but the setup email could not be queued. They can use Forgot password to try again.")
    };

    inertia::flash("toast", message)?;
    Ok(Redirect::to("/admin/users"))
}

pub async fn update(
    Authenticated(actor): Authenticated<User>,
    mut target: User,
    Valid(form): Valid<UpdateUserAccess>,
) -> laravel::Result<Redirect> {
    actor.authorize(UserPolicy::update, &target).await?;

    let requested_ids: Vec<u64> = form.role_ids.into_iter().collect::<BTreeSet<_>>().into_iter().collect();

    let roles = if requested_ids.is_empty() {
        Vec::new()
    } else {
        Role::find_many(&requested_ids).await?
    };

    if roles.len() != requested_ids.len() {
        invalid!(role_ids => "One or more selected roles do not exist.");
    }

    if form.approved {
        if roles.is_empty() {
            invalid!(role_ids => "Assign at least one role when approving a user.");
        }

        if actor.id == target.id && !roles.iter().any(|role| role.slug == Role::ADMIN) {
            invalid!(role_ids => "You cannot remove your own Admin role.");
        }
    } else if actor.id == target.id {
        invalid!(approved => "You cannot revoke your own account approval.");
    }

    let was_approved = target.is_approved();
    let target_name = target.name();
    let approved = form.approved;
    let role_ids_to_sync = if approved { requested_ids } else { Vec::new() };

    db::transaction(async |_| {
        if approved {
            if !was_approved {
                update!(target {
                    approved_at: laravel::now(),
                })
                .await?;
            }
        } else if was_approved {
            update!(target {
                approved_at: None::<Timestamp>,
            })
            .await?;
        }

        target.roles().sync(role_ids_to_sync).await?;

        Ok(())
    })
    .await?;

    let message = match (was_approved, approved) {
        (false, true) => format!("Approved {target_name} and assigned roles."),
        (true, true) => format!("Updated roles for {target_name}."),
        (true, false) => format!("Revoked access for {target_name}."),
        (false, false) => format!("Updated pending status for {target_name}."),
    };

    inertia::flash("toast", message)?;

    Ok(Redirect::back())
}

pub async fn destroy(Authenticated(actor): Authenticated<User>, target: User) -> laravel::Result<Redirect> {
    actor.authorize(UserPolicy::delete, &target).await?;

    let name = target.name();
    let avatar_path = target.avatar_path.clone();

    target.delete().await?;

    if let Some(path) = avatar_path {
        storage::disk("public")?.delete(&path).await?;
    }

    inertia::flash("toast", format!("Removed {name}."))?;

    Ok(Redirect::back())
}
