use laravel::auth::{Access, policy};
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::str::{self, Uuid};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Organization, OrganizationPolicy, Project, User};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum RepositoryKind {
    #[default]
    LaravelRustApp,
    LaravelRustLibrary,
}

impl RepositoryKind {
    pub const fn key(self) -> &'static str {
        match self {
            Self::LaravelRustApp => "laravel_rust_app",
            Self::LaravelRustLibrary => "laravel_rust_library",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::LaravelRustApp => "Laravel Rust App",
            Self::LaravelRustLibrary => "Laravel Rust Library",
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::LaravelRustApp => "App",
            Self::LaravelRustLibrary => "Crate",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::LaravelRustApp => "Full-stack Laravel for Rust web application with Inertia and PostgreSQL.",
            Self::LaravelRustLibrary => "Reusable Cargo library crate built for Laravel for Rust applications.",
        }
    }
}

#[model]
pub struct Repository {
    pub id: u64,
    pub organization_id: u64,
    pub project_id: u64,
    pub name: String,
    pub slug: String,
    pub full_path: String,
    pub kind: RepositoryKind,
    #[default]
    pub default_branch: String,
    pub description: Option<String>,
    pub storage_key: Uuid,
    pub created_by: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub organization: BelongsTo<Organization>,
    #[belongs_to]
    pub project: BelongsTo<Project>,
}

impl Repository {
    pub fn normalize_slug(value: &str) -> String {
        Organization::normalize_slug(value)
    }

    pub fn is_valid_slug(slug: &str) -> bool {
        Organization::is_valid_slug(slug)
    }

    pub fn build_full_path(organization: &Organization, slug: &str) -> String {
        format!("{}/{slug}", organization.full_path)
    }

    pub fn url(&self) -> String {
        format!("/{}", self.full_path)
    }

    pub fn settings_url(&self) -> String {
        format!("/{}/-/settings", self.full_path)
    }

    pub fn ssh_clone_url(&self, host: &str) -> String {
        let hostname = host.split(':').next().unwrap_or(host);
        let port = std::env::var("GIT_SSH_DISPLAY_PORT")
            .ok()
            .or_else(|| std::env::var("GIT_SSH_PORT").ok())
            .and_then(|value| value.parse::<u16>().ok())
            .unwrap_or(22);

        if port == 22 {
            format!("git@{hostname}:{}.git", self.full_path)
        } else {
            format!("ssh://git@{hostname}:{port}/{}.git", self.full_path)
        }
    }

    pub fn http_clone_url(&self, origin: &str) -> String {
        format!("{}/{}.git", origin.trim_end_matches('/'), self.full_path)
    }

    pub async fn find_by_full_path(path: &str) -> laravel::Result<Option<Self>> {
        let normalized = path.trim_matches('/');
        if normalized.is_empty() {
            return Ok(None);
        }

        Self::first_where(Self::full_path.eq(normalized)).await
    }
}

pub struct RepositoryPolicy;

#[policy]
impl RepositoryPolicy {
    pub async fn create(user: &User, project: &Project) -> laravel::Result<Access> {
        let Some(organization) = Organization::find(project.organization_id).await? else {
            return Ok(Access::deny_as_not_found());
        };

        OrganizationPolicy::update(user, &organization).await
    }

    pub async fn view(user: &User, repository: &Repository) -> laravel::Result<Access> {
        let Some(organization) = Organization::find(repository.organization_id).await? else {
            return Ok(Access::deny_as_not_found());
        };

        OrganizationPolicy::view(user, &organization).await
    }

    pub async fn push(user: &User, repository: &Repository) -> laravel::Result<Access> {
        Self::view(user, repository).await
    }

    pub async fn update(user: &User, repository: &Repository) -> laravel::Result<Access> {
        let Some(organization) = Organization::find(repository.organization_id).await? else {
            return Ok(Access::deny_as_not_found());
        };

        OrganizationPolicy::update(user, &organization).await
    }

    pub async fn delete(user: &User, repository: &Repository) -> laravel::Result<Access> {
        let Some(organization) = Organization::find(repository.organization_id).await? else {
            return Ok(Access::deny_as_not_found());
        };

        OrganizationPolicy::delete(user, &organization).await
    }
}

#[factory(Repository)]
pub struct RepositoryFactory;

impl RepositoryFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Repository> {
        let slug = fake.unique().slug();
        let name = slug.replace('-', " ");

        create!(Repository {
            organization: Organization::factory(),
            project: Project::factory(),
            name,
            slug: slug.clone(),
            full_path: slug,
            kind: RepositoryKind::LaravelRustApp,
            storage_key: str::uuid7(),
            description: Some(fake.sentence()),
        })
    }
}
