use laravel::db::Json;
use laravel::model::{BelongsToMany, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::User;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Permission {
    #[serde(rename = "admin.access")]
    AccessAdmin,
    #[serde(rename = "users.manage")]
    ManageUsers,
    #[serde(rename = "roles.manage")]
    ManageRoles,
    #[serde(rename = "workspace.access")]
    AccessWorkspace,
}

impl Permission {
    pub const fn label(self) -> &'static str {
        match self {
            Self::AccessAdmin => "Access admin dashboard",
            Self::ManageUsers => "Approve & manage users",
            Self::ManageRoles => "Manage roles",
            Self::AccessWorkspace => "Access workspace",
        }
    }
}

#[model]
pub struct Role {
    pub id: u64,
    pub slug: String,
    pub name: String,
    pub description: Option<String>,
    pub permissions: Json<Vec<Permission>>,
    #[default]
    pub is_system: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to_many]
    pub users: BelongsToMany<User>,
}

impl Role {
    pub const ADMIN: &'static str = "admin";
    pub const MEMBER: &'static str = "member";

    pub fn has_permission(&self, permission: Permission) -> bool {
        self.slug == Self::ADMIN || self.permissions.contains(&permission)
    }

    pub fn has_admin_permissions(&self) -> bool {
        [
            Permission::AccessAdmin,
            Permission::ManageUsers,
            Permission::ManageRoles,
        ]
        .into_iter()
        .any(|permission| self.has_permission(permission))
    }

    pub async fn find_by_slug(slug: &str) -> laravel::Result<Option<Self>> {
        Self::first_where(Self::slug.eq(slug)).await
    }

    pub async fn find_or_create_system(slug: &str) -> laravel::Result<Self> {
        let (name, description, permissions) = match slug {
            Self::ADMIN => (
                "Admin",
                "Full administrative access to approve accounts, assign roles, and manage the platform.",
                vec![
                    Permission::AccessAdmin,
                    Permission::ManageUsers,
                    Permission::ManageRoles,
                    Permission::AccessWorkspace,
                ],
            ),
            Self::MEMBER => (
                "Member",
                "Standard approved member with access to the DevOption workspace.",
                vec![Permission::AccessWorkspace],
            ),
            other => (other, "Custom role.", vec![Permission::AccessWorkspace]),
        };

        Self::first_or_create(
            Self::slug.eq(slug),
            create!(Role {
                slug,
                name,
                description: Some(description.to_owned()),
                permissions: Json(permissions),
                is_system: matches!(slug, Self::ADMIN | Self::MEMBER),
            }),
        )
        .await
    }
}

#[factory(Role)]
pub struct RoleFactory;

impl RoleFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Role> {
        let slug = fake.unique().slug();
        let name = slug.clone();

        create!(Role {
            slug,
            name,
            description: Some(fake.sentence()),
            permissions: Json(vec![Permission::AccessWorkspace]),
        })
    }
}
