pub mod authentication;
pub mod dashboard;
pub mod impersonations;
pub mod infrastructure;
pub mod mail;
pub mod organizations;
pub mod pipelines;
pub mod roles;
pub mod users;

use laravel::storage;
use serde::Serialize;

use crate::models::{Organization, Permission, Role, User};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminStats {
    pub total_users: u64,
    pub pending_users: u64,
    pub approved_users: u64,
    pub admin_users: u64,
    pub total_roles: usize,
    pub total_organizations: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleChip {
    pub id: u64,
    pub slug: String,
    pub name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminUserRow {
    pub id: u64,
    pub first_name: String,
    pub last_name: String,
    pub name: String,
    pub initials: String,
    pub email: String,
    pub avatar_url: Option<String>,
    pub approved: bool,
    pub approved_at: Option<String>,
    pub two_factor_enabled: bool,
    pub is_self: bool,
    pub can_be_impersonated: bool,
    pub roles: Vec<RoleChip>,
    pub created_at: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionLabel {
    pub key: String,
    pub label: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleSummary {
    pub id: u64,
    pub slug: String,
    pub name: String,
    pub description: Option<String>,
    pub is_system: bool,
    pub permissions: Vec<PermissionLabel>,
    pub users_count: u64,
}

pub fn permission_label(permission: Permission) -> PermissionLabel {
    PermissionLabel {
        key: serde_json::to_value(permission)
            .ok()
            .and_then(|value| value.as_str().map(str::to_owned))
            .unwrap_or_default(),
        label: permission.label().to_owned(),
    }
}

pub fn all_permissions() -> Vec<PermissionLabel> {
    [
        Permission::AccessWorkspace,
        Permission::AccessAdmin,
        Permission::ManageUsers,
        Permission::ManageRoles,
    ]
    .into_iter()
    .map(permission_label)
    .collect()
}

pub async fn load_stats(total_roles: usize) -> laravel::Result<AdminStats> {
    let total_users = User::query().count().await?;
    let pending_users = User::query().filter(User::approved_at.is_null()).count().await?;
    let approved_users = total_users.saturating_sub(pending_users);
    let admin_users = User::query()
        .filter(User::approved_at.is_not_null())
        .has_where(User::roles, Role::slug.eq(Role::ADMIN))
        .count()
        .await?;

    let total_organizations = Organization::query().count().await?;

    Ok(AdminStats {
        total_users,
        pending_users,
        approved_users,
        admin_users,
        total_roles,
        total_organizations,
    })
}

pub async fn serialize_users(actor_id: u64, loaded_users: Vec<User>) -> laravel::Result<Vec<AdminUserRow>> {
    let disk = storage::disk("public")?;
    let mut users = Vec::with_capacity(loaded_users.len());

    for user in loaded_users {
        let can_be_impersonated = user.id != actor_id
            && user.is_approved()
            && !user.roles.is_empty()
            && !user.roles.iter().any(Role::has_admin_permissions);
        let avatar_url = match &user.avatar_path {
            Some(path) => Some(disk.url(path).await?),
            None => None,
        };
        let mut role_chips: Vec<RoleChip> = user
            .roles
            .iter()
            .map(|role| RoleChip {
                id: role.id,
                slug: role.slug.clone(),
                name: role.name.clone(),
            })
            .collect();
        role_chips.sort_by(|left, right| left.name.cmp(&right.name));

        users.push(AdminUserRow {
            id: user.id,
            name: user.name(),
            initials: user.initials(),
            first_name: user.first_name,
            last_name: user.last_name,
            email: user.email,
            avatar_url,
            approved: user.approved_at.is_some(),
            approved_at: user.approved_at.map(|ts| ts.to_string()),
            two_factor_enabled: user.two_factor_secret.is_some() && user.two_factor_confirmed_at.is_some(),
            is_self: user.id == actor_id,
            can_be_impersonated,
            roles: role_chips,
            created_at: user.created_at.to_string(),
        });
    }

    Ok(users)
}

pub async fn load_role_summaries() -> laravel::Result<Vec<RoleSummary>> {
    let loaded_roles = Role::query()
        .order_by(Role::is_system.desc())
        .order_by(Role::name)
        .get()
        .await?;

    let mut roles = Vec::with_capacity(loaded_roles.len());
    for role in loaded_roles {
        let users_count = role.users().query().count().await?;
        let permissions = role.permissions.iter().copied().map(permission_label).collect();

        roles.push(RoleSummary {
            id: role.id,
            slug: role.slug,
            name: role.name,
            description: role.description,
            is_system: role.is_system,
            permissions,
            users_count,
        });
    }

    Ok(roles)
}
