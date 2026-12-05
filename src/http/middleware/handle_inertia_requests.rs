use std::collections::BTreeSet;

use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use laravel::storage;
use serde::Serialize;
use serde_json::json;

use crate::models::{Permission, Role, User};
use crate::support::impersonation::{SESSION_KEY, SupportSession};

#[derive(Serialize)]
struct AuthRole {
    id: u64,
    slug: String,
    name: String,
}

#[derive(Serialize)]
struct AuthUser {
    id: u64,
    first_name: String,
    last_name: String,
    name: String,
    initials: String,
    email: String,
    avatar_url: Option<String>,
    two_factor_enabled: bool,
    approved: bool,
    has_access: bool,
    is_admin: bool,
    roles: Vec<AuthRole>,
    permissions: Vec<Permission>,
}

impl AuthUser {
    async fn from_user(user: User) -> laravel::Result<Self> {
        let name = user.name();
        let initials = user.initials();
        let two_factor_enabled = user.has_two_factor_enabled();
        let approved = user.is_approved();
        let avatar_url = match &user.avatar_path {
            Some(path) => Some(storage::disk("public")?.url(path).await?),
            None => None,
        };

        let loaded_roles = user.roles().query().order_by(Role::name).get().await?;
        let has_access = approved && !loaded_roles.is_empty();
        let is_admin = approved && loaded_roles.iter().any(|role| role.slug == Role::ADMIN);

        let mut permission_set = BTreeSet::new();
        let mut permissions = Vec::new();
        if approved {
            for role in &loaded_roles {
                for &permission in role.permissions.iter() {
                    if permission_set.insert(permission.label()) {
                        permissions.push(permission);
                    }
                }
            }
        }

        let roles = loaded_roles
            .into_iter()
            .map(|role| AuthRole {
                id: role.id,
                slug: role.slug,
                name: role.name,
            })
            .collect();

        Ok(Self {
            id: user.id,
            first_name: user.first_name,
            last_name: user.last_name,
            name,
            initials,
            email: user.email,
            avatar_url,
            two_factor_enabled,
            approved,
            has_access,
            is_admin,
            roles,
            permissions,
        })
    }
}

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let impersonating = request
            .session()
            .ok()
            .and_then(|session| session.get::<SupportSession>(SESSION_KEY))
            .is_some();
        let user = match request.user::<User>().await? {
            Some(user) => Some(AuthUser::from_user(user).await?),
            None => None,
        };

        let pending_users_count = if user.as_ref().is_some_and(|user| user.is_admin) {
            Some(User::query().filter(User::approved_at.is_null()).count().await?)
        } else {
            None
        };

        Ok(props! {
            name => laravel::config().app.name.clone(),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
            auth => json!({ "user": user, "impersonating": impersonating }),
            admin => json!({ "pendingUsersCount": pending_users_count }),
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }

    fn configure(&self, config: inertia::Config) -> inertia::Config {
        config.encrypt_history(true)
    }
}
